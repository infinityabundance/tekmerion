//! Native port of `tools/scalar_calculus_metrics.py` (T11.131.7a).
//!
//! Deterministic before/after code metrics for the shared scalar arithmetic
//! calculus consolidation. Reads two committed git trees only. **Not on the
//! verdict path.**

use std::fs;
use std::path::PathBuf;

use crate::tools::calculus_metrics_util as u;
use crate::tools::gov_util;
use crate::tools::json::Json;

const SCHEMA: &str = "tekmerion.scalar-calculus-metrics/1";
const TASK: &str = "T11.116.20";

const FILES: &[&str] = &[
    "src/tools/arith_derive/scalar_calculus.rs",
    "src/tools/arith_derive/mod.rs",
    "src/tools/arith_derive/weighted_sum.rs",
    "src/tools/arith_derive/montgomery.rs",
    "src/tools/arith_derive/relational_ir.rs",
    "tests/t11_116_20_scalar_calculus.rs",
];

const REUSED_MODULES: &[&str] = &[
    "src/tools/arith_derive/weighted_sum.rs",
    "src/tools/arith_derive/montgomery.rs",
];

const CONSOLIDATED: &[&str] = &[
    "src/tools/arith_derive/mod.rs",
    "src/tools/arith_derive/weighted_sum.rs",
    "src/tools/arith_derive/montgomery.rs",
];

const PRIMITIVE_CALLS: &[&str] = &[
    "LocalLimbProductCarry::new",
    "LimbSplit::new",
    "carry_recurrence(",
    "PositionalLimbSum::new",
];

fn reuse_counts(text: Option<&str>) -> Json {
    let imports = u::count_super_imports(text, "scalar_calculus");
    let (sites, _total) = u::primitive_call_sites(text, PRIMITIVE_CALLS);
    let mut map = std::collections::BTreeMap::new();
    for (name, count) in sites {
        map.insert(name, Json::UInt(count));
    }
    Json::object([
        ("scalar_calculus_imports", Json::UInt(imports)),
        ("primitive_call_sites", Json::Obj(map)),
    ])
}

fn reuse_total(text: Option<&str>) -> u64 {
    u::primitive_call_sites(text, PRIMITIVE_CALLS).1
}

fn build_document(root: &PathBuf, base_ref: &str, after_ref: &str) -> Result<Json, String> {
    let base = u::rev_parse(root, base_ref)
        .map_err(|error| format!("scalar_calculus_metrics: cannot resolve {base_ref}: {error}"))?;
    let after = u::rev_parse(root, after_ref)
        .map_err(|error| format!("scalar_calculus_metrics: cannot resolve {after_ref}: {error}"))?;

    let mut files = Vec::new();
    for path in FILES {
        let before_raw = u::git_show(root, &base, path)?;
        let after_raw = u::git_show(root, &after, path)?;
        let before_text = u::text_of(before_raw.as_deref())?;
        let after_text = u::text_of(after_raw.as_deref())?;
        let before_lines = u::line_count(before_text.as_deref());
        let after_lines = u::line_count(after_text.as_deref());
        files.push(Json::object([
            ("path", Json::Str((*path).to_string())),
            ("before_present", Json::Bool(before_text.is_some())),
            ("before_lines", Json::UInt(before_lines)),
            (
                "before_bytes",
                Json::UInt(u::byte_count(before_text.as_deref())),
            ),
            ("after_present", Json::Bool(after_text.is_some())),
            ("after_lines", Json::UInt(after_lines)),
            (
                "after_bytes",
                Json::UInt(u::byte_count(after_text.as_deref())),
            ),
            (
                "delta_lines",
                Json::Int(after_lines as i64 - before_lines as i64),
            ),
        ]));
    }

    let shared_raw = u::git_show(root, &after, "src/tools/arith_derive/scalar_calculus.rs")?;
    let shared_text = u::text_of(shared_raw.as_deref())?;
    let declarations = u::primitive_declarations(shared_text.as_deref());

    let mut reuse = std::collections::BTreeMap::new();
    for path in REUSED_MODULES {
        let before_raw = u::git_show(root, &base, path)?;
        let after_raw = u::git_show(root, &after, path)?;
        let before_text = u::text_of(before_raw.as_deref())?;
        let after_text = u::text_of(after_raw.as_deref())?;
        let before = reuse_counts(before_text.as_deref());
        let after_counts = reuse_counts(after_text.as_deref());
        let delta =
            reuse_total(after_text.as_deref()) as i64 - reuse_total(before_text.as_deref()) as i64;
        reuse.insert(
            (*path).to_string(),
            Json::object([
                ("before", before),
                ("after", after_counts),
                ("delta_calls", Json::Int(delta)),
            ]),
        );
    }

    let mut before_consolidated = 0u64;
    let mut after_consolidated = 0u64;
    for path in CONSOLIDATED {
        let before_raw = u::git_show(root, &base, path)?;
        let after_raw = u::git_show(root, &after, path)?;
        let before_text = u::text_of(before_raw.as_deref())?;
        let after_text = u::text_of(after_raw.as_deref())?;
        before_consolidated += u::line_count(before_text.as_deref());
        after_consolidated += u::line_count(after_text.as_deref());
    }

    let declaration_items = declarations
        .iter()
        .map(|(kind, name)| {
            Json::object([
                ("kind", Json::Str(kind.clone())),
                ("name", Json::Str(name.clone())),
            ])
        })
        .collect();

    Ok(Json::object([
        ("schema", Json::Str(SCHEMA.to_string())),
        ("task", Json::Str(TASK.to_string())),
        ("base_ref", Json::Str(base)),
        ("after_ref", Json::Str(after)),
        ("files", Json::Arr(files)),
        (
            "shared_module",
            Json::object([
                (
                    "path",
                    Json::Str("src/tools/arith_derive/scalar_calculus.rs".to_string()),
                ),
                ("present", Json::Bool(shared_text.is_some())),
                ("lines", Json::UInt(u::line_count(shared_text.as_deref()))),
                ("bytes", Json::UInt(u::byte_count(shared_text.as_deref()))),
                (
                    "primitive_declaration_count",
                    Json::UInt(declarations.len() as u64),
                ),
                ("primitive_declarations", Json::Arr(declaration_items)),
            ]),
        ),
        ("reuse", Json::Obj(reuse)),
        (
            "consolidated_modules",
            Json::object([
                (
                    "paths",
                    Json::Arr(
                        CONSOLIDATED
                            .iter()
                            .map(|p| Json::Str((*p).to_string()))
                            .collect(),
                    ),
                ),
                ("before_lines", Json::UInt(before_consolidated)),
                ("after_lines", Json::UInt(after_consolidated)),
                (
                    "delta_lines",
                    Json::Int(after_consolidated as i64 - before_consolidated as i64),
                ),
            ]),
        ),
    ]))
}

const USAGE: &str =
    "usage: scalar_calculus_metrics [-h] --base-ref BASE_REF --after-ref AFTER_REF [--out OUT]";

pub fn run_cli(argv: &[String]) -> i32 {
    let mut base_ref: Option<String> = None;
    let mut after_ref: Option<String> = None;
    let mut out: Option<String> = None;
    let mut i = 0usize;
    while i < argv.len() {
        let arg = argv[i].as_str();
        match arg {
            "-h" | "--help" => {
                println!("{USAGE}");
                return 0;
            }
            "--base-ref" | "--after-ref" | "--out" => {
                let Some(value) = argv.get(i + 1) else {
                    eprintln!("{USAGE}");
                    eprintln!(
                        "scalar_calculus_metrics: error: argument {arg}: expected one argument"
                    );
                    return 2;
                };
                match arg {
                    "--base-ref" => base_ref = Some(value.clone()),
                    "--after-ref" => after_ref = Some(value.clone()),
                    _ => out = Some(value.clone()),
                }
                i += 2;
            }
            _ => {
                if let Some(value) = arg.strip_prefix("--base-ref=") {
                    base_ref = Some(value.to_string());
                    i += 1;
                } else if let Some(value) = arg.strip_prefix("--after-ref=") {
                    after_ref = Some(value.to_string());
                    i += 1;
                } else if let Some(value) = arg.strip_prefix("--out=") {
                    out = Some(value.to_string());
                    i += 1;
                } else {
                    eprintln!("{USAGE}");
                    eprintln!("scalar_calculus_metrics: error: unrecognized arguments: {arg}");
                    return 2;
                }
            }
        }
    }
    let (Some(base_ref), Some(after_ref)) = (base_ref, after_ref) else {
        eprintln!("{USAGE}");
        eprintln!("scalar_calculus_metrics: error: the following arguments are required: --base-ref, --after-ref");
        return 2;
    };
    let root = u::repo_root();
    let document = match build_document(&root, &base_ref, &after_ref) {
        Ok(document) => document,
        Err(message) => {
            eprintln!("{message}");
            return 1;
        }
    };
    let mut text = gov_util::encode_pretty_sorted(&document, 2, true);
    text.push('\n');
    if let Some(out_path) = out {
        if let Err(error) = fs::write(&out_path, text.as_bytes()) {
            eprintln!("scalar_calculus_metrics: cannot write {out_path}: {error}");
            return 1;
        }
        println!("scalar_calculus_metrics: wrote {out_path}");
    } else {
        print!("{text}");
    }
    0
}
