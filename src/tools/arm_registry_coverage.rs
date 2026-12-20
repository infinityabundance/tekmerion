//! Native port of `tools/arm_registry_coverage.py` (T11.131.6).
//! **Not on the verdict path.**

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use crate::tools::csv;
use crate::tools::gov_util;
use crate::tools::json::{self, Json};
use crate::tools::measurement_util::PValue;
use crate::tools::sha256;

pub const PROTOCOL: &str = "tekmerion-arm-registry-coverage";
pub const VERSION: i64 = 1;
pub const REGISTRY_NAMES: [&str; 3] = ["BIGNUM_OPS", "ARM_BIGNUM_OPS", "ARM_STEM_OPS"];

fn repo_root() -> PathBuf {
    std::env::var("TEKMERION_REPO_ROOT")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from(env!("CARGO_MANIFEST_DIR")))
}

pub fn read_registry(source: &Path) -> Result<BTreeMap<String, Vec<String>>, String> {
    let text = fs::read_to_string(source)
        .map_err(|error| format!("cannot read {}: {error}", source.display()))?;
    let mut found: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let bytes = text.as_bytes();
    let _ = bytes;
    let mut search = 0usize;
    while let Some(rel) = text[search..].find("const ") {
        let i = search + rel;
        let mut j = i + 6;
        let b = text.as_bytes();
        while j < b.len() && (b[j] == b' ' || b[j] == b'\t' || b[j] == b'\n' || b[j] == b'\r') {
            j += 1;
        }
        let start = j;
        while j < b.len()
            && ((b[j] as char).is_ascii_uppercase()
                || (b[j] as char).is_ascii_digit()
                || b[j] == b'_')
        {
            j += 1;
        }
        let name = &text[start..j];
        if REGISTRY_NAMES.contains(&name) {
            let rest = &text[j..];
            if let Some(colon) = rest.find(':') {
                let after_colon = &rest[colon + 1..];
                if let Some(eq) = after_colon.find('=') {
                    let after_eq = after_colon[eq + 1..].trim_start();
                    if let Some(body) = after_eq.strip_prefix("&[") {
                        if let Some(end) = body.find("];") {
                            let inner = &body[..end];
                            let mut strings = Vec::new();
                            let mut parts = inner.split('"');
                            let _ = parts.next();
                            loop {
                                let Some(value) = parts.next() else { break };
                                if parts.next().is_none() {
                                    break;
                                }
                                strings.push(value.to_string());
                            }
                            found.insert(name.to_string(), strings);
                        }
                    }
                }
            }
        }
        search = i + 6;
    }
    for name in REGISTRY_NAMES {
        found.entry(name.to_string()).or_default();
    }
    Ok(found)
}

fn boundary(rest: &str, op: &str) -> bool {
    if !rest.starts_with(op) {
        return false;
    }
    rest[op.len()..]
        .chars()
        .next()
        .map(|c| c == '_' || c == '.')
        .unwrap_or(false)
}

pub fn classify(
    task: &str,
    registry: &BTreeMap<String, Vec<String>>,
) -> (Option<String>, Option<String>) {
    if task.contains(".word_") {
        return (Some("word".to_string()), Some("word".to_string()));
    }
    let is_arm = task.starts_with("arm.");
    if let Some(at) = task.find("bignum_") {
        let rest = &task[at + "bignum_".len()..];
        for op in registry.get("BIGNUM_OPS").map(Vec::as_slice).unwrap_or(&[]) {
            if boundary(rest, op) {
                return (Some(op.clone()), Some("bignum_ops".to_string()));
            }
        }
        if is_arm {
            for op in registry
                .get("ARM_BIGNUM_OPS")
                .map(Vec::as_slice)
                .unwrap_or(&[])
            {
                if boundary(rest, op) {
                    return (Some(op.clone()), Some("arm_bignum_ops".to_string()));
                }
            }
        }
        return (None, None);
    }
    if is_arm {
        let after = &task["arm.".len()..];
        let base = after.split('.').next().unwrap_or("");
        for op in registry
            .get("ARM_STEM_OPS")
            .map(Vec::as_slice)
            .unwrap_or(&[])
        {
            if base == op
                || (base.starts_with(op)
                    && base[op.len()..]
                        .chars()
                        .next()
                        .map(|c| c == '_')
                        .unwrap_or(false))
            {
                return (Some(op.clone()), Some("arm_stem_ops".to_string()));
            }
        }
    }
    (None, None)
}

pub fn candidate_token(task: &str) -> String {
    let rest = task.splitn(2, '.').nth(1).unwrap_or("");
    let stem = rest.split('.').next().unwrap_or("");
    if let Some(after) = stem.strip_prefix("bignum_") {
        after
            .split(|c| c == '_' || c == '.')
            .next()
            .unwrap_or("")
            .to_string()
    } else {
        stem.to_string()
    }
}

fn rel_or_abs(root: &Path, path: &Path) -> String {
    let abs = gov_util::abspath(path);
    let root_abs = gov_util::abspath(root);
    if abs.starts_with(&root_abs) {
        gov_util::relpath(&abs, &root_abs)
            .to_string_lossy()
            .replace('\\', "/")
    } else {
        path.to_string_lossy().replace('\\', "/")
    }
}

fn inc(map: &mut BTreeMap<String, i64>, key: String) {
    *map.entry(key).or_insert(0) += 1;
}

fn sorted_counts(map: &BTreeMap<String, i64>) -> PValue {
    PValue::Obj(
        map.iter()
            .map(|(k, v)| (k.clone(), PValue::int(*v)))
            .collect(),
    )
}

fn json_py_str(value: &Json) -> String {
    match value {
        Json::Str(text) => text.clone(),
        Json::Null => "None".to_string(),
        _ => String::new(),
    }
}

pub fn build_report(
    root: &Path,
    csv_path: &Path,
    registry_path: &Path,
    census_path: &Path,
) -> Result<PValue, String> {
    let registry = read_registry(registry_path)?;
    let csv_text = fs::read_to_string(csv_path)
        .map_err(|error| format!("cannot read {}: {error}", csv_path.display()))?;
    let all_rows = csv::parse_dicts(&csv_text)?;
    let mut arm_rows: Vec<&BTreeMap<String, String>> = all_rows
        .iter()
        .filter(|row| row.get("arch").map(String::as_str) == Some("arm"))
        .collect();
    arm_rows.sort_by(|a, b| {
        a.get("task")
            .cloned()
            .unwrap_or_default()
            .cmp(&b.get("task").cloned().unwrap_or_default())
    });

    let mut census: BTreeMap<String, (String, String)> = BTreeMap::new();
    if census_path.is_file() {
        let bytes = fs::read(census_path)
            .map_err(|error| format!("cannot read {}: {error}", census_path.display()))?;
        let data = json::parse_exact(&bytes)?;
        if let Some(tasks) = data.get("tasks").and_then(Json::as_array) {
            for entry in tasks {
                if entry.get_str("arch") == Some("arm") {
                    if let Some(task) = entry.get_str("task") {
                        census.insert(
                            task.to_string(),
                            (
                                json_py_str(
                                    entry.get("stage").unwrap_or(&Json::Str(String::new())),
                                ),
                                json_py_str(
                                    entry.get("reason").unwrap_or(&Json::Str(String::new())),
                                ),
                            ),
                        );
                    }
                }
            }
        }
    }

    let mut detail: Vec<PValue> = Vec::new();
    let mut by_csv_op: BTreeMap<String, i64> = BTreeMap::new();
    let mut by_family: BTreeMap<String, i64> = BTreeMap::new();
    let mut by_registry_op: BTreeMap<String, i64> = BTreeMap::new();
    let mut missing_by_token: BTreeMap<String, i64> = BTreeMap::new();
    let mut recognised = 0i64;
    let mut census_rows = 0i64;
    let mut census_recognised = 0i64;
    let mut census_missing_tokens: BTreeSet<String> = BTreeSet::new();

    for row in &arm_rows {
        let task = row.get("task").cloned().unwrap_or_default();
        let op_csv = row.get("op").cloned().unwrap_or_default();
        let family = row.get("family").cloned().unwrap_or_default();
        let status = row.get("status").cloned().unwrap_or_default();
        let (token, where_list) = classify(&task, &registry);
        let registered = token.is_some();
        let cand = candidate_token(&task);
        inc(&mut by_csv_op, op_csv.clone());
        inc(&mut by_family, family.clone());
        if let Some(token) = &token {
            inc(&mut by_registry_op, token.clone());
            recognised += 1;
        } else {
            inc(&mut missing_by_token, cand.clone());
        }
        let in_census = census.contains_key(&task);
        let mut fields: Vec<(String, PValue)> = vec![
            ("task".into(), PValue::str(task.clone())),
            ("op".into(), PValue::str(op_csv)),
            ("family".into(), PValue::str(family)),
            ("status".into(), PValue::str(status)),
            ("registered".into(), PValue::Bool(registered)),
            (
                "registry_token".into(),
                token
                    .as_ref()
                    .map(|t| PValue::str(t.clone()))
                    .unwrap_or(PValue::Null),
            ),
            (
                "registry_list".into(),
                where_list
                    .as_ref()
                    .map(|t| PValue::str(t.clone()))
                    .unwrap_or(PValue::Null),
            ),
            ("candidate_token".into(), PValue::str(cand.clone())),
            ("in_census".into(), PValue::Bool(in_census)),
        ];
        if in_census {
            census_rows += 1;
            if registered {
                census_recognised += 1;
            } else {
                census_missing_tokens.insert(cand);
            }
            if let Some((stage, reason)) = census.get(&task) {
                fields.push(("census_stage".into(), PValue::str(stage.clone())));
                fields.push(("census_reason".into(), PValue::str(reason.clone())));
            }
        }
        detail.push(PValue::Obj(fields));
    }

    let total = detail.len() as i64;
    let missing_op_tokens: Vec<String> = missing_by_token.keys().cloned().collect();
    let census_missing_list: Vec<String> = census_missing_tokens.into_iter().collect();
    let summary = PValue::Obj(vec![
        ("arm_rows".into(), PValue::int(total)),
        ("recognised".into(), PValue::int(recognised)),
        ("missing".into(), PValue::int(total - recognised)),
        ("by_csv_op".into(), sorted_counts(&by_csv_op)),
        ("by_registry_op".into(), sorted_counts(&by_registry_op)),
        ("by_family".into(), sorted_counts(&by_family)),
        (
            "missing_op_tokens".into(),
            PValue::Arr(
                missing_op_tokens
                    .iter()
                    .map(|s| PValue::str(s.clone()))
                    .collect(),
            ),
        ),
        ("missing_by_op".into(), sorted_counts(&missing_by_token)),
        ("census_rows".into(), PValue::int(census_rows)),
        ("census_recognised".into(), PValue::int(census_recognised)),
        (
            "census_missing_op_tokens".into(),
            PValue::Arr(
                census_missing_list
                    .iter()
                    .map(|s| PValue::str(s.clone()))
                    .collect(),
            ),
        ),
    ]);
    let registry_pv = PValue::Obj(vec![
        (
            "bignum_ops".into(),
            PValue::Arr(
                registry
                    .get("BIGNUM_OPS")
                    .cloned()
                    .unwrap_or_default()
                    .into_iter()
                    .map(PValue::str)
                    .collect(),
            ),
        ),
        (
            "arm_bignum_ops".into(),
            PValue::Arr(
                registry
                    .get("ARM_BIGNUM_OPS")
                    .cloned()
                    .unwrap_or_default()
                    .into_iter()
                    .map(PValue::str)
                    .collect(),
            ),
        ),
        (
            "arm_stem_ops".into(),
            PValue::Arr(
                registry
                    .get("ARM_STEM_OPS")
                    .cloned()
                    .unwrap_or_default()
                    .into_iter()
                    .map(PValue::str)
                    .collect(),
            ),
        ),
    ]);
    let census_sha = if census_path.is_file() {
        sha256::hex_file(census_path)?
    } else {
        String::new()
    };
    Ok(PValue::Obj(vec![
        ("protocol".into(), PValue::str(PROTOCOL)),
        ("version".into(), PValue::int(VERSION)),
        (
            "generated_by".into(),
            PValue::str("tools/arm_registry_coverage.py"),
        ),
        (
            "sources".into(),
            PValue::Obj(vec![
                (
                    "coverage_csv".into(),
                    PValue::str(rel_or_abs(root, csv_path)),
                ),
                (
                    "coverage_csv_sha256".into(),
                    PValue::str(sha256::hex_file(csv_path)?),
                ),
                (
                    "registry_source".into(),
                    PValue::str(rel_or_abs(root, registry_path)),
                ),
                (
                    "registry_source_sha256".into(),
                    PValue::str(sha256::hex_file(registry_path)?),
                ),
                ("census".into(), PValue::str(rel_or_abs(root, census_path))),
                ("census_sha256".into(), PValue::str(census_sha)),
            ]),
        ),
        ("registry".into(), registry_pv),
        ("summary".into(), summary),
        ("rows".into(), PValue::Arr(detail)),
    ]))
}

pub fn render_md(report: &PValue) -> String {
    let s = report.get("summary").unwrap();
    let reg = report.get("registry").unwrap();
    let mut lines: Vec<String> = Vec::new();
    lines.push("# ARM operation-registry coverage (T11.91.2)".into());
    lines.push(String::new());
    lines.push(
        "Generated by `tools/arm_registry_coverage.py` from `research/axis-a/coverage.csv` and the registry lists read from `src/tools/emit.rs`. `recognised` means the task id is admitted to the emitter's operation registry; it does **not** mean a close exists or that any theorem was checked."
            .into(),
    );
    lines.push(String::new());
    let arm_rows = s.get_i64("arm_rows").unwrap_or(0);
    let recognised = s.get_i64("recognised").unwrap_or(0);
    let missing = s.get_i64("missing").unwrap_or(0);
    let census_rows = s.get_i64("census_rows").unwrap_or(0);
    let census_recognised = s.get_i64("census_recognised").unwrap_or(0);
    lines.push(format!("- ARM rows: **{arm_rows}**"));
    lines.push(format!("- Recognised: **{recognised}/{arm_rows}**"));
    lines.push(format!("- Missing: **{missing}**"));
    lines.push(format!(
        "- Sealed census rows recognised: **{census_recognised}/{census_rows}**"
    ));
    lines.push(String::new());
    lines.push("```".into());
    lines.push(format!("arm_registry_recognised {recognised}/{arm_rows}"));
    let missing_tokens = s.get("missing_op_tokens").unwrap();
    lines.push(format!(
        "arm_missing_op_tokens: {}",
        missing_tokens.dumps_compact(false, true)
    ));
    lines.push(format!(
        "census_registry_recognised {census_recognised}/{census_rows}"
    ));
    lines.push(format!(
        "census_missing_op_tokens: {}",
        s.get("census_missing_op_tokens")
            .unwrap()
            .dumps_compact(false, true)
    ));
    lines.push("```".into());
    lines.push(String::new());
    lines.push("## Registry source".into());
    lines.push(String::new());
    lines.push("| list | tokens |".into());
    lines.push("| --- | --- |".into());
    for key in ["bignum_ops", "arm_bignum_ops", "arm_stem_ops"] {
        let tokens = reg
            .get(key)
            .and_then(PValue::as_arr)
            .map(|items| {
                items
                    .iter()
                    .filter_map(PValue::as_str)
                    .map(|t| format!("`{t}`"))
                    .collect::<Vec<_>>()
                    .join(", ")
            })
            .unwrap_or_default();
        lines.push(format!("| `{key}` | {tokens} |"));
    }
    lines.push(String::new());
    lines.push("## Recognised rows by registry token".into());
    lines.push(String::new());
    lines.push("| token | rows |".into());
    lines.push("| --- | --- |".into());
    if let Some(map) = s.get("by_registry_op").and_then(PValue::as_obj) {
        for (token, count) in map {
            lines.push(format!("| `{token}` | {} |", count.as_i64().unwrap_or(0)));
        }
    }
    lines.push(String::new());
    lines.push("## All ARM rows by ledger op".into());
    lines.push(String::new());
    lines.push("| op | rows |".into());
    lines.push("| --- | --- |".into());
    if let Some(map) = s.get("by_csv_op").and_then(PValue::as_obj) {
        for (op, count) in map {
            lines.push(format!("| `{op}` | {} |", count.as_i64().unwrap_or(0)));
        }
    }
    lines.push(String::new());
    lines.push("## Missing (unregistered) tokens".into());
    lines.push(String::new());
    lines.push("| candidate token | rows |".into());
    lines.push("| --- | --- |".into());
    if let Some(map) = s.get("missing_by_op").and_then(PValue::as_obj) {
        for (token, count) in map {
            lines.push(format!("| `{token}` | {} |", count.as_i64().unwrap_or(0)));
        }
    }
    lines.push(String::new());
    lines.push("## Sealed refusal-census tasks".into());
    lines.push(String::new());
    lines.push("| task | ledger op | census stage | registered | registry token |".into());
    lines.push("| --- | --- | --- | --- | --- |".into());
    if let Some(rows) = report.get("rows").and_then(PValue::as_arr) {
        for row in rows {
            if row.get_bool("in_census") != Some(true) {
                continue;
            }
            let task = row.get_str("task").unwrap_or("");
            let op = row.get_str("op").unwrap_or("");
            let stage = row.get_str("census_stage").unwrap_or("");
            let registered = row.get_bool("registered").unwrap_or(false);
            let token = row
                .get_str("registry_token")
                .map(|t| format!("`{t}`"))
                .unwrap_or_else(|| "—".to_string());
            lines.push(format!(
                "| `{task}` | `{op}` | {stage} | {} | {token} |",
                if registered { "yes" } else { "no" }
            ));
        }
    }
    lines.push(String::new());
    lines.join("\n")
}

struct Args {
    coverage_csv: PathBuf,
    registry_source: PathBuf,
    census: PathBuf,
    json: PathBuf,
    md: PathBuf,
}

fn parse_args(argv: &[String], root: &Path) -> Result<Args, i32> {
    let mut args = Args {
        coverage_csv: root.join("research/axis-a/coverage.csv"),
        registry_source: root.join("src/tools/emit.rs"),
        census: root.join("research/sealed/population2/sealed-refusals-sealedguard2.json"),
        json: root.join("research/axis-a/arm-registry-coverage.json"),
        md: root.join("research/axis-a/arm-registry-coverage.md"),
    };
    let mut i = 0usize;
    while i < argv.len() {
        let arg = argv[i].as_str();
        let key = if let Some(value) = arg.strip_prefix("--coverage-csv=") {
            args.coverage_csv = PathBuf::from(value);
            i += 1;
            continue;
        } else if let Some(value) = arg.strip_prefix("--registry-source=") {
            args.registry_source = PathBuf::from(value);
            i += 1;
            continue;
        } else if let Some(value) = arg.strip_prefix("--census=") {
            args.census = PathBuf::from(value);
            i += 1;
            continue;
        } else if let Some(value) = arg.strip_prefix("--json=") {
            args.json = PathBuf::from(value);
            i += 1;
            continue;
        } else if let Some(value) = arg.strip_prefix("--md=") {
            args.md = PathBuf::from(value);
            i += 1;
            continue;
        } else {
            arg
        };
        let known = matches!(
            key,
            "--coverage-csv" | "--registry-source" | "--census" | "--json" | "--md"
        );
        if known {
            if i + 1 >= argv.len() {
                eprintln!("arm_registry_coverage: error: argument {key}: expected one argument");
                return Err(2);
            }
            let value = PathBuf::from(&argv[i + 1]);
            i += 2;
            match key {
                "--coverage-csv" => args.coverage_csv = value,
                "--registry-source" => args.registry_source = value,
                "--census" => args.census = value,
                "--json" => args.json = value,
                "--md" => args.md = value,
                _ => unreachable!(),
            }
        } else {
            eprintln!("arm_registry_coverage: error: unrecognized arguments: {arg}");
            return Err(2);
        }
    }
    Ok(args)
}

pub fn run_cli(argv: &[String]) -> i32 {
    let root = gov_util::realpath_py(&repo_root());
    let args = match parse_args(argv, &root) {
        Ok(args) => args,
        Err(code) => return code,
    };
    let report = match build_report(
        &root,
        &args.coverage_csv,
        &args.registry_source,
        &args.census,
    ) {
        Ok(report) => report,
        Err(error) => {
            eprintln!("arm_registry_coverage: {error}");
            return 1;
        }
    };
    let json_text = format!("{}\n", report.dumps_pretty(2, false, true));
    let md_text = render_md(&report);
    if let Some(parent) = args.json.parent() {
        let _ = fs::create_dir_all(parent);
    }
    if let Err(error) = fs::write(&args.json, &json_text) {
        eprintln!("arm_registry_coverage: {error}");
        return 1;
    }
    if let Some(parent) = args.md.parent() {
        let _ = fs::create_dir_all(parent);
    }
    if let Err(error) = fs::write(&args.md, &md_text) {
        eprintln!("arm_registry_coverage: {error}");
        return 1;
    }
    let s = report.get("summary").unwrap();
    let arm_rows = s.get_i64("arm_rows").unwrap_or(0);
    let recognised = s.get_i64("recognised").unwrap_or(0);
    let census_rows = s.get_i64("census_rows").unwrap_or(0);
    let census_recognised = s.get_i64("census_recognised").unwrap_or(0);
    println!("arm_registry_recognised {recognised}/{arm_rows}");
    println!(
        "arm_missing_op_tokens: {}",
        s.get("missing_op_tokens")
            .unwrap()
            .dumps_compact(false, true)
    );
    println!("census_registry_recognised {census_recognised}/{census_rows}");
    println!(
        "census_missing_op_tokens: {}",
        s.get("census_missing_op_tokens")
            .unwrap()
            .dumps_compact(false, true)
    );
    println!("wrote {}", args.json.display());
    println!("wrote {}", args.md.display());
    0
}
