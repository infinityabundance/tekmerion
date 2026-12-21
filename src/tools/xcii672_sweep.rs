//! Native port of `research/experiments/xcii672/run_sweep.py` (Part C,
//! T11.131.7g).

use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

use crate::tools::py_json::{self, ParseOptions, J};
use crate::tools::sha256;
use crate::tools::xcii669_sweep::{run_one_madd, CAP, TIMEOUT};
use crate::tools::xcii6_generator::{self as gen, FreezeRecord, Paths};
use crate::tools::xcii6_sweep::{
    classify_count_madd, count_ledger_lines, get_i64, get_or_null, get_str, get_truthy,
    ledger_path, py_repr_bool, py_repr_opt, rate_table, rel, sha256_file, type_truthy, Counts,
};

pub const TASK: &str = "x86.bignum_madd.BIGNUM_MADD_CORRECT";
pub const DEFAULT_GENERATOR_MANIFEST: &str = "research/experiments/xcii672/generator-manifest.json";
pub const DEFAULT_RESULTS: &str = ".bench/xcii672/results.jsonl";
pub const DEFAULT_VARIANT_MANIFEST: &str = "research/experiments/xcii672/variant-manifest.json";
pub const DEFAULT_SWEEP_FREEZE: &str = "research/experiments/xcii672/sweep-freeze.json";
pub const DEFAULT_LEDGER: &str = ".bench/xcii672/sessions.jsonl";

fn read_json(path: &Path) -> Result<J, String> {
    let text = fs::read_to_string(path)
        .map_err(|error| format!("cannot read {}: {error}", path.display()))?;
    py_json::parse(&text, ParseOptions::relaxed())
        .map_err(|error| format!("{}: {error:?}", path.display()))
}

pub fn load_fresh_plan(path: &Path) -> Result<(J, Vec<J>), String> {
    let data = read_json(path)?;
    let block = data
        .get("operators")
        .and_then(|ops| ops.get("schedule_reordering"))
        .ok_or_else(|| "generator manifest missing schedule_reordering".to_string())?;
    let variants = block
        .get("variants")
        .and_then(J::as_arr)
        .ok_or_else(|| "schedule_reordering missing variants".to_string())?;
    let seed = data
        .get("seeds")
        .and_then(|s| s.get("schedule_reordering"))
        .cloned()
        .unwrap_or(J::Null);
    let mut items = Vec::new();
    for v in variants {
        items.push(J::obj(vec![
            ("part", J::str("fresh")),
            ("operator", J::str("schedule_reordering")),
            ("index", get_or_null(v, "index")),
            ("candidate_index", get_or_null(v, "candidate_index")),
            ("attempt", get_or_null(v, "attempt")),
            ("seed", seed.clone()),
            ("object", get_or_null(v, "object")),
            ("object_sha256", get_or_null(v, "object_sha256")),
            ("object_bytes", get_or_null(v, "object_bytes")),
            ("query", get_or_null(v, "generated_query")),
            ("query_sha256", get_or_null(v, "generated_query_sha256")),
            (
                "query_equals_frozen",
                get_or_null(v, "generated_query_equals_frozen"),
            ),
            ("emitter_command", get_or_null(v, "emitter_command")),
            ("emitter_rc", get_or_null(v, "emitter_rc")),
            ("emitter_cap_line", get_or_null(v, "emitter_cap_line")),
            ("emitter_stdout", get_or_null(v, "emitter_stdout")),
            ("emitter_stderr", get_or_null(v, "emitter_stderr")),
            ("answer", get_or_null(v, "answer")),
            ("answer_sha256", get_or_null(v, "answer_sha256")),
            ("answer_bytes", get_or_null(v, "answer_bytes")),
            ("emitter_refusal_class", get_or_null(v, "refusal_class")),
            ("emitter_refusal_text", get_or_null(v, "refusal_text")),
            ("metadata", get_or_null(v, "metadata")),
            (
                "layout",
                J::obj(vec![
                    ("text_size", get_or_null(v, "text_size")),
                    ("ret_full_offset", get_or_null(v, "ret_full_offset")),
                    ("ret_stripped_offset", get_or_null(v, "ret_stripped_offset")),
                    ("derived_code_span", get_or_null(v, "derived_code_span")),
                    ("derived_exit_label", get_or_null(v, "derived_exit_label")),
                    ("layout_changed", get_or_null(v, "layout_changed")),
                ]),
            ),
            (
                "labels_and_targets_preserved",
                get_or_null(v, "labels_and_targets_preserved"),
            ),
            (
                "object_control_flow_preserved",
                get_or_null(v, "object_control_flow_preserved"),
            ),
        ]));
    }
    Ok((data, items))
}

pub fn build_entries(
    items: &[J],
    rows: &[J],
    root: &Path,
) -> Result<(Vec<J>, Counts, Vec<(String, i64)>), String> {
    let mut entries = Vec::new();
    let mut counts = Counts::default();
    let mut admission_counts: Vec<(String, i64)> = Vec::new();
    for item in items {
        let part = get_str(item, "part").unwrap_or("");
        let op = get_str(item, "operator").unwrap_or("");
        let idx = get_i64(item, "index").unwrap_or(0);
        let row = rows
            .iter()
            .find(|r| get_str(r, "part") == Some(part) && get_i64(r, "index") == Some(idx))
            .cloned()
            .unwrap_or_else(|| J::obj(Vec::<(String, J)>::new()));
        let status = get_str(&row, "kernel_status")
            .unwrap_or("not-run")
            .to_string();
        let log_value = get_or_null(&row, "log");
        let transcript_sha = if type_truthy(&log_value) {
            J::str(sha256_file(&root.join(log_value.as_str().unwrap_or("")))?)
        } else {
            J::Null
        };
        let answer_sha_item = get_or_null(item, "answer_sha256");
        let answer_equals_standard = answer_sha_item.as_str()
            == Some(crate::tools::xcii672_generate::CONFIG.expected_baseline_answer_sha256);
        let entry = J::obj(vec![
            ("part", J::str(part)),
            ("operator", J::str(op)),
            ("index", J::int(idx)),
            ("candidate_index", get_or_null(item, "candidate_index")),
            ("attempt", get_or_null(item, "attempt")),
            ("seed", get_or_null(item, "seed")),
            ("object", get_or_null(item, "object")),
            ("object_sha256", get_or_null(item, "object_sha256")),
            ("object_bytes", get_or_null(item, "object_bytes")),
            ("query", get_or_null(item, "query")),
            ("query_sha256", get_or_null(item, "query_sha256")),
            (
                "query_equals_frozen",
                get_or_null(item, "query_equals_frozen"),
            ),
            ("emitter_rc", get_or_null(item, "emitter_rc")),
            (
                "emitted",
                J::bool(
                    get_i64(item, "emitter_rc") == Some(0)
                        && type_truthy(&get_or_null(item, "answer")),
                ),
            ),
            ("emitter_command", get_or_null(item, "emitter_command")),
            ("emitter_cap_line", get_or_null(item, "emitter_cap_line")),
            ("emitter_stdout", get_or_null(item, "emitter_stdout")),
            ("emitter_stderr", get_or_null(item, "emitter_stderr")),
            (
                "emitter_refusal_class",
                get_or_null(item, "emitter_refusal_class"),
            ),
            (
                "emitter_refusal_text",
                get_or_null(item, "emitter_refusal_text"),
            ),
            ("answer", get_or_null(item, "answer")),
            ("answer_sha256", answer_sha_item),
            ("answer_bytes", get_or_null(item, "answer_bytes")),
            ("answer_equals_standard", J::bool(answer_equals_standard)),
            ("kernel_status", J::str(status)),
            ("verdict_line", get_or_null(&row, "verdict_line")),
            ("status", get_or_null(&row, "status")),
            ("theorem", get_or_null(&row, "theorem")),
            ("hyp", get_or_null(&row, "hyp")),
            ("frees", get_or_null(&row, "frees")),
            ("axiom_mask", get_or_null(&row, "axiom_mask")),
            ("axiom_mask_ok", get_or_null(&row, "axiom_mask_ok")),
            ("conclusion_sha256", get_or_null(&row, "conclusion_sha256")),
            (
                "verdict_object_sha256",
                get_or_null(&row, "verdict_object_sha256"),
            ),
            (
                "object_bound",
                row.get("object_bound").cloned().unwrap_or(J::bool(false)),
            ),
            (
                "checked",
                row.get("checked").cloned().unwrap_or(J::bool(false)),
            ),
            ("admission_class", get_or_null(&row, "admission_class")),
            ("rejection_line", get_or_null(&row, "rejection_line")),
            ("closed", get_or_null(&row, "closed")),
            ("residual_marker", get_or_null(&row, "residual_marker")),
            ("tactic_exception", get_or_null(&row, "tactic_exception")),
            ("residual_text", get_or_null(&row, "residual_text")),
            (
                "tactic_exception_text",
                get_or_null(&row, "tactic_exception_text"),
            ),
            ("sealed_rc", get_or_null(&row, "sealed_rc")),
            ("kernel_rc", get_or_null(&row, "kernel_rc")),
            ("kernel_cap_line", get_or_null(&row, "kernel_cap_line")),
            ("outer_cap_line", get_or_null(&row, "outer_cap_line")),
            ("elapsed_s", get_or_null(&row, "elapsed_s")),
            ("log", log_value),
            ("transcript_sha256", transcript_sha),
            ("workdir", get_or_null(&row, "workdir")),
            ("note", get_or_null(&row, "note")),
            ("layout", get_or_null(item, "layout")),
            (
                "labels_and_targets_preserved",
                get_or_null(item, "labels_and_targets_preserved"),
            ),
            (
                "object_control_flow_preserved",
                get_or_null(item, "object_control_flow_preserved"),
            ),
            ("mutations", get_or_null(item, "metadata")),
        ]);
        classify_count_madd(&entry, &mut counts);
        if let Some(adm) = get_str(&entry, "admission_class").filter(|s| !s.is_empty()) {
            if let Some((_, c)) = admission_counts.iter_mut().find(|(k, _)| k == adm) {
                *c += 1;
            } else {
                admission_counts.push((adm.to_string(), 1));
            }
        }
        entries.push(entry);
    }
    Ok((entries, counts, admission_counts))
}

pub fn write_manifest(
    path: &Path,
    root: &Path,
    generator_manifest: &Path,
    generator_data: &J,
    items: &[J],
    rows: &[J],
    stop: &str,
    freeze_before: &FreezeRecord,
    freeze_after: &FreezeRecord,
    freeze_unchanged: bool,
    ledger_info: J,
) -> Result<J, String> {
    let (entries, counts, admission_counts) = build_entries(items, rows, root)?;
    let manifest = J::obj(vec![
        ("manifest", J::str(rel(root, path))),
        ("experiment", J::str("XCII.672")),
        (
            "task",
            J::str("XCII.672 fresh-seed x86 bignum_madd schedule-reordering population sealed-kernel verification under the refrozen release engine (seed 6721, 8G cap)"),
        ),
        ("generator_manifest", J::str(rel(root, generator_manifest))),
        (
            "generator_manifest_sha256",
            J::str(sha256_file(generator_manifest)?),
        ),
        (
            "seeds",
            generator_data.get("seeds").cloned().unwrap_or(J::Null),
        ),
        (
            "operators_order",
            J::arr(vec![J::str("schedule_reordering")]),
        ),
        ("freeze_before", freeze_before.to_json()),
        ("freeze_after", freeze_after.to_json()),
        ("freeze_unchanged", J::bool(freeze_unchanged)),
        ("ledger", ledger_info),
        ("stop", J::str(stop)),
        (
            "part_c",
            J::obj(vec![
                (
                    "target",
                    generator_data
                        .get("targets")
                        .and_then(|t| t.get("schedule_reordering"))
                        .cloned()
                        .unwrap_or(J::Null),
                ),
                (
                    "candidate_budget",
                    generator_data
                        .get("targets")
                        .and_then(|t| t.get("schedule_reordering_candidate_budget"))
                        .cloned()
                        .unwrap_or(J::Null),
                ),
                (
                    "dedupe_prior_manifests",
                    generator_data
                        .get("dedupe")
                        .and_then(|d| d.get("prior_manifests"))
                        .cloned()
                        .unwrap_or(J::Null),
                ),
                (
                    "dedupe_prior_digests_union_count",
                    generator_data
                        .get("dedupe")
                        .and_then(|d| d.get("prior_digests_union_count"))
                        .cloned()
                        .unwrap_or(J::Null),
                ),
                (
                    "dedupe_all_distinct",
                    generator_data
                        .get("dedupe")
                        .and_then(|d| d.get("all_distinct"))
                        .cloned()
                        .unwrap_or(J::Null),
                ),
                (
                    "dedupe_prior_overlap_selected",
                    generator_data
                        .get("dedupe")
                        .and_then(|d| d.get("prior_overlap_selected"))
                        .cloned()
                        .unwrap_or(J::Null),
                ),
                (
                    "dedupe_duplicates_skipped_by_kind",
                    generator_data
                        .get("dedupe")
                        .and_then(|d| d.get("duplicates_skipped_by_kind"))
                        .cloned()
                        .unwrap_or(J::Null),
                ),
            ]),
        ),
        (
            "counts",
            J::obj(vec![
                ("fresh", counts.to_json()),
                ("overall", counts.to_json()),
            ]),
        ),
        ("overall_counts", counts.to_json()),
        (
            "pass_rates",
            J::obj(vec![
                ("fresh", rate_table(&counts)),
                ("overall", rate_table(&counts)),
            ]),
        ),
        (
            "admission_class_counts",
            J::obj(
                admission_counts
                    .into_iter()
                    .map(|(k, v)| (k, J::int(v)))
                    .collect::<Vec<(String, J)>>(),
            ),
        ),
        ("variants", J::arr(entries)),
    ]);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let text = format!("{}\n", manifest.dumps_pretty(2, false, true));
    fs::write(path, text).map_err(|e| e.to_string())?;
    Ok(manifest)
}

pub fn write_sweep_freeze(
    path: &Path,
    root: &Path,
    generator_manifest: &Path,
    generator_data: &J,
    freeze_before: &FreezeRecord,
    freeze_after: &FreezeRecord,
    freeze_unchanged: bool,
    ledger: &J,
    stop: &str,
) -> Result<J, String> {
    let frozen_path = root.join("research/sealed/frozen.json");
    let frozen = read_json(&frozen_path)?;
    let mut bins: Vec<(String, J)> = Vec::new();
    if let Some(entries) = frozen.get("engine_binaries").and_then(J::as_arr) {
        for entry in entries {
            if let Some(name) = entry.get("name").and_then(J::as_str) {
                if let Some((_, existing)) = bins.iter_mut().find(|(n, _)| n == name) {
                    *existing = entry.clone();
                } else {
                    bins.push((name.to_string(), entry.clone()));
                }
            }
        }
    }
    let bin = |name: &str| -> J {
        bins.iter()
            .find(|(n, _)| n == name)
            .map(|(_, v)| v.clone())
            .unwrap_or(J::Null)
    };
    let emit_x86 = bin("emit_x86");
    let emit = bin("emit");
    let cargo_lock = frozen.get("cargo_lock").cloned().unwrap_or(J::Null);
    let frozen_json_sha = sha256_file(&frozen_path)?;
    let generator_path = root.join("research/experiments/xcii672/generate_madd_variants.py");
    let generator_sha = sha256_file(&generator_path)?;
    let population_sha = sha256_file(generator_manifest)?;
    let mut config_pairs: Vec<(String, J)> = Vec::new();
    let mut keys: Vec<String> = std::env::vars()
        .map(|(k, _)| k)
        .filter(|k| k.starts_with("TEKMERION_") && k != "TEKMERION_CAP_LEDGER")
        .collect();
    keys.sort();
    for key in keys {
        let value = std::env::var(&key).unwrap_or_default();
        config_pairs.push((key, J::str(value)));
    }
    let hol = frozen.get("hol").cloned().unwrap_or(J::Null);
    let mut hol_entry_pairs: Vec<(String, J)> = Vec::new();
    if let Some(entry) = hol.get("entry_point") {
        let path = entry.get("path").and_then(J::as_str).unwrap_or("");
        let sha = entry.get("sha256").and_then(J::as_str).unwrap_or("");
        hol_entry_pairs.push((path.to_string(), J::str(sha)));
    }
    let map_sha = |items: Option<&J>| -> J {
        let mut pairs: Vec<(String, J)> = Vec::new();
        if let Some(J::Arr(entries)) = items {
            for item in entries {
                let path = item.get("path").and_then(J::as_str).unwrap_or("");
                let sha = item.get("sha256").and_then(J::as_str).unwrap_or("");
                pairs.push((path.to_string(), J::str(sha)));
            }
        }
        J::obj(pairs)
    };
    let identity = J::obj(vec![
        (
            "emitter_sha256",
            emit_x86.get("sha256").cloned().unwrap_or(J::Null),
        ),
        (
            "emit_sha256",
            emit.get("sha256").cloned().unwrap_or(J::Null),
        ),
        (
            "cargo_lock_sha256",
            cargo_lock.get("sha256").cloned().unwrap_or(J::Null),
        ),
        ("frozen_json_sha256", J::str(&frozen_json_sha)),
        (
            "git_revision",
            freeze_before
                .git_revision
                .clone()
                .map(J::str)
                .unwrap_or(J::Null),
        ),
        ("generator_sha256", J::str(&generator_sha)),
        ("population_manifest_sha256", J::str(&population_sha)),
        (
            "seeds",
            generator_data.get("seeds").cloned().unwrap_or(J::Null),
        ),
        (
            "kernel",
            J::obj(vec![
                ("hol_entry", J::obj(hol_entry_pairs)),
                ("library_digests", map_sha(hol.get("library"))),
                (
                    "kernel_library_digests",
                    map_sha(frozen.get("kernel_library")),
                ),
            ]),
        ),
        ("configuration", J::obj(config_pairs)),
        (
            "budgets",
            J::obj(vec![
                ("cap", J::str(CAP)),
                ("timeout", J::str(TIMEOUT)),
                ("emit_timeout", J::str("300")),
            ]),
        ),
    ]);
    let variant_manifest = root.join(DEFAULT_VARIANT_MANIFEST);
    let ledger_path_value = ledger.get("path").and_then(J::as_str).unwrap_or("");
    let records_in_ledger = count_ledger_lines(&root.join(ledger_path_value));
    let data = J::obj(vec![
        ("schema", J::str("tekmerion-sweep-freeze/2")),
        ("experiment", J::str("XCII.672")),
        ("task", J::str("T11.108.11")),
        (
            "generator_path",
            J::str("research/experiments/xcii672/generate_madd_variants.py"),
        ),
        ("generator_sha256", J::str(&generator_sha)),
        (
            "population_manifest_path",
            J::str(rel(root, generator_manifest)),
        ),
        ("population_manifest_sha256", J::str(&population_sha)),
        (
            "variant_manifest_path",
            J::str(rel(root, &variant_manifest)),
        ),
        ("frozen_json_path", J::str("research/sealed/frozen.json")),
        ("frozen_json_sha256", J::str(&frozen_json_sha)),
        (
            "engine_profile",
            frozen.get("engine_profile").cloned().unwrap_or(J::Null),
        ),
        (
            "emitter_sha256",
            emit_x86.get("sha256").cloned().unwrap_or(J::Null),
        ),
        (
            "emitter_bytes",
            emit_x86.get("bytes").cloned().unwrap_or(J::Null),
        ),
        (
            "emit_sha256",
            emit.get("sha256").cloned().unwrap_or(J::Null),
        ),
        ("emit_bytes", emit.get("bytes").cloned().unwrap_or(J::Null)),
        (
            "cargo_lock_sha256",
            cargo_lock.get("sha256").cloned().unwrap_or(J::Null),
        ),
        (
            "cargo_lock_bytes",
            cargo_lock.get("bytes").cloned().unwrap_or(J::Null),
        ),
        (
            "git_revision",
            freeze_before
                .git_revision
                .clone()
                .map(J::str)
                .unwrap_or(J::Null),
        ),
        (
            "seeds",
            generator_data.get("seeds").cloned().unwrap_or(J::Null),
        ),
        ("identity", identity),
        ("live_freeze_before", freeze_before.to_json()),
        ("live_freeze_after", freeze_after.to_json()),
        ("freeze_unchanged", J::bool(freeze_unchanged)),
        ("ledger", ledger.clone()),
        ("records_in_ledger", J::int(records_in_ledger)),
        ("stop", J::str(stop)),
    ]);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let text = format!("{}\n", data.dumps_pretty(2, false, true));
    fs::write(path, text).map_err(|e| e.to_string())?;
    Ok(data)
}

struct Args {
    generator_manifest: String,
    results: String,
    write_manifest: String,
    sweep_freeze: String,
    ledger: String,
    max: i64,
    help: bool,
}

fn parse_args(argv: &[String]) -> Result<Args, String> {
    let mut args = Args {
        generator_manifest: DEFAULT_GENERATOR_MANIFEST.into(),
        results: DEFAULT_RESULTS.into(),
        write_manifest: DEFAULT_VARIANT_MANIFEST.into(),
        sweep_freeze: DEFAULT_SWEEP_FREEZE.into(),
        ledger: DEFAULT_LEDGER.into(),
        max: 0,
        help: false,
    };
    let mut i = 0usize;
    while i < argv.len() {
        let arg = &argv[i];
        let (flag, inline) = match arg.split_once('=') {
            Some((f, v)) => (f, Some(v.to_string())),
            None => (arg.as_str(), None),
        };
        let mut take = |i: &mut usize| -> Result<String, String> {
            if let Some(v) = inline.clone() {
                return Ok(v);
            }
            *i += 1;
            argv.get(*i)
                .cloned()
                .ok_or_else(|| format!("argument {flag}: expected one argument"))
        };
        match flag {
            "-h" | "--help" => args.help = true,
            "--generator-manifest" => args.generator_manifest = take(&mut i)?,
            "--results" => args.results = take(&mut i)?,
            "--write-manifest" => args.write_manifest = take(&mut i)?,
            "--sweep-freeze" => args.sweep_freeze = take(&mut i)?,
            "--ledger" => args.ledger = take(&mut i)?,
            "--max" => {
                let value = take(&mut i)?;
                args.max = value
                    .parse::<i64>()
                    .map_err(|_| format!("argument --max: invalid int value: '{value}'"))?;
            }
            other => return Err(format!("unrecognized arguments: {other}")),
        }
        i += 1;
    }
    Ok(args)
}

pub fn run_cli(argv: &[String], root: &Path) -> i32 {
    match run_cli_inner(argv, root) {
        Ok(code) => code,
        Err(gen::GenError::Die(message)) => {
            eprintln!("generate_madd_variants: {message} (refusing; nothing is fetched)");
            2
        }
        Err(gen::GenError::Runtime(message)) => {
            eprintln!("{message}");
            1
        }
    }
}

fn run_cli_inner(argv: &[String], root: &Path) -> gen::GResult<i32> {
    let args = parse_args(argv).map_err(gen::GenError::Runtime)?;
    if args.help {
        println!("usage: run_sweep.py [-h] [--generator-manifest GENERATOR_MANIFEST] [--results RESULTS] [--write-manifest WRITE_MANIFEST] [--sweep-freeze SWEEP_FREEZE] [--ledger LEDGER] [--max MAX]");
        return Ok(0);
    }
    let generator_manifest = root.join(&args.generator_manifest);
    let ledger = ledger_path(root, &args.ledger);
    if let Some(parent) = ledger.parent() {
        fs::create_dir_all(parent)?;
    }
    std::env::set_var(
        "TEKMERION_CAP_LEDGER",
        ledger.to_string_lossy().into_owned(),
    );
    let mut env = std::env::vars().collect::<Vec<(String, String)>>();
    env.retain(|(k, _)| k != "TEKMERION_CAP_LEDGER");
    env.push((
        "TEKMERION_CAP_LEDGER".to_string(),
        ledger.to_string_lossy().into_owned(),
    ));
    if !generator_manifest.is_file() {
        eprintln!(
            "run_sweep: missing generator manifest {}",
            generator_manifest.display()
        );
        return Ok(2);
    }
    let (generator_data, fresh_items) =
        load_fresh_plan(&generator_manifest).map_err(gen::GenError::Runtime)?;
    if fresh_items.len() != 20 {
        eprintln!(
            "run_sweep: expected 20 fresh variants, got {}",
            fresh_items.len()
        );
        return Ok(2);
    }
    let ledger_before = count_ledger_lines(&ledger);
    println!(
        "sweep: ledger={} records_before={ledger_before}",
        rel(root, &ledger)
    );
    let gen_config = &crate::tools::xcii672_generate::CONFIG;
    let gen_paths = Paths::new(gen_config, root);
    let freeze_before = gen::verify_frozen(gen_config, &gen_paths)?;
    println!(
        "sweep: freeze ok emit_x86={} emit={} Cargo.lock={} frozen_json={} rev={}",
        freeze_before
            .checks
            .get(0)
            .map(|c| c.live_sha256.as_str())
            .unwrap_or(""),
        freeze_before
            .checks
            .get(1)
            .map(|c| c.live_sha256.as_str())
            .unwrap_or(""),
        freeze_before
            .checks
            .get(2)
            .map(|c| c.live_sha256.as_str())
            .unwrap_or(""),
        freeze_before.frozen_json_sha256,
        freeze_before
            .git_revision
            .as_deref()
            .unwrap_or("")
            .chars()
            .take(12)
            .collect::<String>()
    );
    let results_path = root.join(&args.results);
    if let Some(parent) = results_path.parent() {
        fs::create_dir_all(parent)?;
    }
    let mut rows: Vec<J> = Vec::new();
    let mut done: BTreeSet<(String, i64)> = BTreeSet::new();
    if results_path.is_file() {
        let text = fs::read_to_string(&results_path)?;
        for line in text.lines() {
            if line.trim().is_empty() {
                continue;
            }
            let row = py_json::parse(line, ParseOptions::relaxed())
                .map_err(|e| gen::GenError::Runtime(format!("{e:?}")))?;
            done.insert((
                get_str(&row, "part").unwrap_or("").to_string(),
                get_i64(&row, "index").unwrap_or(0),
            ));
            rows.push(row);
        }
    }
    let log_dir = root.join(".bench/xcii672/fresh_logs");
    let manifest_path = root.join(&args.write_manifest);
    let mut new_runs = 0i64;
    for item in &fresh_items {
        let part = get_str(item, "part").unwrap_or("fresh");
        let idx = get_i64(item, "index").unwrap_or(0);
        let key = (part.to_string(), idx);
        if done.contains(&key) {
            continue;
        }
        if args.max != 0 && new_runs >= args.max {
            break;
        }
        let workdir = root.join(format!(".bench/xcii672/fresh_{idx:03}"));
        let (row, elapsed) = run_one_madd(
            item,
            root,
            &ledger,
            &env,
            &log_dir,
            &workdir,
            "emitter refused this variant; no answer to check",
            CAP,
            TIMEOUT,
        );
        let mut full_members: Vec<(String, J)> = vec![
            ("part".to_string(), J::str(part)),
            (
                "operator".to_string(),
                J::str(get_str(item, "operator").unwrap_or("")),
            ),
            ("index".to_string(), J::int(idx)),
            ("seed".to_string(), get_or_null(item, "seed")),
        ];
        if let J::Obj(members) = &row {
            for (k, v) in members {
                if let Some((_, existing)) = full_members.iter_mut().find(|(e, _)| e == k) {
                    *existing = v.clone();
                } else {
                    full_members.push((k.clone(), v.clone()));
                }
            }
        }
        let full = J::obj(full_members);
        {
            use std::io::Write;
            let mut handle = fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(&results_path)?;
            writeln!(handle, "{}", full.dumps_default(false))?;
        }
        rows.push(full.clone());
        done.insert(key);
        new_runs += 1;
        println!(
            "[{:2}/{}] {:<5} {:<20} {:03} {:<12} hyp={} frees={} mask={} theorem={} bound={} adm={} rc={} {:.1}s",
            done.len(),
            fresh_items.len(),
            part,
            get_str(item, "operator").unwrap_or(""),
            idx,
            get_str(&full, "kernel_status").unwrap_or(""),
            py_repr_opt(&get_or_null(&full, "hyp")),
            py_repr_opt(&get_or_null(&full, "frees")),
            py_repr_opt(&get_or_null(&full, "axiom_mask")),
            py_repr_opt(&get_or_null(&full, "theorem")),
            py_repr_bool(&get_or_null(&full, "object_bound")),
            py_repr_opt(&get_or_null(&full, "admission_class")),
            py_repr_opt(&get_or_null(&full, "sealed_rc")),
            elapsed
        );
        let ledger_info = J::obj(vec![
            ("path", J::str(rel(root, &ledger))),
            ("records_before", J::int(ledger_before)),
            ("records_after", J::int(count_ledger_lines(&ledger))),
        ]);
        write_manifest(
            &manifest_path,
            root,
            &generator_manifest,
            &generator_data,
            &fresh_items,
            &rows,
            "in progress",
            &freeze_before,
            &freeze_before,
            true,
            ledger_info,
        )
        .map_err(gen::GenError::Runtime)?;
    }
    let freeze_after = gen::verify_frozen(gen_config, &gen_paths)?;
    let freeze_unchanged = FreezeRecord::freeze_identical(&freeze_before, &freeze_after);
    if !freeze_unchanged {
        eprintln!("sweep: FREEZE CHANGED DURING RUN");
        let ledger_info = J::obj(vec![
            ("path", J::str(rel(root, &ledger))),
            ("records_before", J::int(ledger_before)),
            ("records_after", J::int(count_ledger_lines(&ledger))),
        ]);
        write_manifest(
            &manifest_path,
            root,
            &generator_manifest,
            &generator_data,
            &fresh_items,
            &rows,
            "freeze changed during run",
            &freeze_before,
            &freeze_after,
            false,
            ledger_info,
        )
        .map_err(gen::GenError::Runtime)?;
        return Ok(3);
    }
    println!("sweep: freeze unchanged after run");
    let attempted: BTreeSet<(String, i64)> = rows
        .iter()
        .map(|r| {
            (
                get_str(r, "part").unwrap_or("").to_string(),
                get_i64(r, "index").unwrap_or(0),
            )
        })
        .collect();
    let all_done = fresh_items.iter().all(|item| {
        attempted.contains(&(
            get_str(item, "part").unwrap_or("").to_string(),
            get_i64(item, "index").unwrap_or(0),
        ))
    });
    let stop = if all_done {
        format!("completed all {} variants", fresh_items.len())
    } else {
        format!(
            "stopped after {}/{} variants",
            attempted.len(),
            fresh_items.len()
        )
    };
    let ledger_after = count_ledger_lines(&ledger);
    let ledger_info = J::obj(vec![
        ("path", J::str(rel(root, &ledger))),
        ("records_before", J::int(ledger_before)),
        ("records_after", J::int(ledger_after)),
        (
            "records_added_by_invocation",
            J::int(ledger_after - ledger_before),
        ),
    ]);
    let manifest = write_manifest(
        &manifest_path,
        root,
        &generator_manifest,
        &generator_data,
        &fresh_items,
        &rows,
        &stop,
        &freeze_before,
        &freeze_after,
        freeze_unchanged,
        ledger_info.clone(),
    )
    .map_err(gen::GenError::Runtime)?;
    write_sweep_freeze(
        &root.join(&args.sweep_freeze),
        root,
        &generator_manifest,
        &generator_data,
        &freeze_before,
        &freeze_after,
        freeze_unchanged,
        &ledger_info,
        &stop,
    )
    .map_err(gen::GenError::Runtime)?;
    let dump = |key: &str| {
        manifest
            .get(key)
            .cloned()
            .unwrap_or(J::Null)
            .dumps_default(true)
    };
    println!("counts: {}", dump("counts"));
    println!("pass_rates: {}", dump("pass_rates"));
    println!("admission_class_counts: {}", dump("admission_class_counts"));
    println!("stop: {stop}");
    println!("manifest: {}", args.write_manifest);
    println!("sweep-freeze: {}", args.sweep_freeze);
    Ok(0)
}
