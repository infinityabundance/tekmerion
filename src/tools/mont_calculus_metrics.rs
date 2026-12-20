//! Native port of `tools/mont_calculus_metrics.py` (T11.131.7a).
//!
//! Deterministic before/after code metrics for the unified Montgomery
//! calculus refactor, including unchanged OCaml bridge-support counts.
//! Reads two committed git trees only. **Not on the verdict path.**

use std::collections::BTreeSet;
use std::fs;
use std::path::PathBuf;

use crate::tools::calculus_metrics_util as u;
use crate::tools::gov_util;
use crate::tools::json::Json;

const SCHEMA: &str = "tekmerion.mont-calculus-metrics/1";
const TASK: &str = "T11.116.22";

const FILES: &[&str] = &[
    "src/tools/arith_derive/mont_calculus.rs",
    "src/tools/arith_derive/mod.rs",
    "src/tools/arith_derive/montgomery.rs",
    "src/tools/arith_derive/mont_unguarded_primitives.rs",
    "src/tools/emit.rs",
    "tests/t11_116_22_mont_calculus.rs",
];

const REUSED_MODULES: &[&str] = &["src/tools/arith_derive/montgomery.rs", "src/tools/emit.rs"];

const CONSOLIDATED: &[&str] = &[
    "src/tools/arith_derive/mod.rs",
    "src/tools/arith_derive/montgomery.rs",
    "src/tools/emit.rs",
];

const PRIMITIVE_CALLS: &[&str] = &[
    "MontOperation::",
    "MontArithmetic",
    "MontConstructionCore",
    "MontOutputContract",
    "MontOutputObligation",
    "local_limb_relation",
    "recipe_for_contract",
    "MontUnguardedRecipe",
    "LocalLimbProductCarry::new",
    "QuotientRemainder::new",
    "ConditionalCorrection::new",
];

const OCAML_BRIDGES: &[&str] = &["tools/bridge_fwd_mont.ml", "tools/bridge_cmul.ml"];

fn reuse_counts(text: Option<&str>) -> Json {
    let imports = u::count_super_imports(text, "mont_calculus");
    let (sites, _total) = u::primitive_call_sites(text, PRIMITIVE_CALLS);
    let mut map = std::collections::BTreeMap::new();
    for (name, count) in sites {
        map.insert(name, Json::UInt(count));
    }
    Json::object([
        ("mont_calculus_imports", Json::UInt(imports)),
        ("primitive_call_sites", Json::Obj(map)),
    ])
}

fn reuse_total(text: Option<&str>) -> u64 {
    u::primitive_call_sites(text, PRIMITIVE_CALLS).1
}

fn ocaml_bridge_counts(text: Option<&str>) -> Json {
    let Some(text) = text else {
        return Json::object([
            ("present", Json::Bool(false)),
            ("lines", Json::UInt(0)),
            ("bytes", Json::UInt(0)),
            ("sha256", Json::Null),
            ("prefixed_definitions", Json::UInt(0)),
            ("prefixed_suffixes", Json::Arr(Vec::new())),
        ]);
    };
    let (defs, suffixes) = u::ocaml_prefixed_defs(Some(text));
    Json::object([
        ("present", Json::Bool(true)),
        ("lines", Json::UInt(u::line_count(Some(text)))),
        ("bytes", Json::UInt(u::byte_count(Some(text)))),
        (
            "sha256",
            Json::Str(u::digest(Some(text)).unwrap_or_default()),
        ),
        ("prefixed_definitions", Json::UInt(defs)),
        (
            "prefixed_suffixes",
            Json::Arr(suffixes.iter().map(|s| Json::Str(s.clone())).collect()),
        ),
    ])
}

fn build_document(root: &PathBuf, base_ref: &str, after_ref: &str) -> Result<Json, String> {
    let base = u::rev_parse(root, base_ref)
        .map_err(|error| format!("mont_calculus_metrics: cannot resolve {base_ref}: {error}"))?;
    let after = u::rev_parse(root, after_ref)
        .map_err(|error| format!("mont_calculus_metrics: cannot resolve {after_ref}: {error}"))?;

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

    let shared_raw = u::git_show(root, &after, "src/tools/arith_derive/mont_calculus.rs")?;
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

    let mut bridges = std::collections::BTreeMap::new();
    let mut suffix_sets: Vec<BTreeSet<String>> = Vec::new();
    for path in OCAML_BRIDGES {
        let before_raw = u::git_show(root, &base, path)?;
        let after_raw = u::git_show(root, &after, path)?;
        let before_text = u::text_of(before_raw.as_deref())?;
        let after_text = u::text_of(after_raw.as_deref())?;
        let before = ocaml_bridge_counts(before_text.as_deref());
        let after_counts = ocaml_bridge_counts(after_text.as_deref());
        let unchanged = before_text == after_text;
        bridges.insert(
            (*path).to_string(),
            Json::object([
                ("before", before),
                ("after", after_counts),
                ("unchanged", Json::Bool(unchanged)),
            ]),
        );
        let (_, suffixes) = u::ocaml_prefixed_defs(after_text.as_deref());
        suffix_sets.push(suffixes.into_iter().collect());
    }
    let shared_suffixes: Vec<String> = if suffix_sets.len() == 2 {
        suffix_sets[0]
            .intersection(&suffix_sets[1])
            .cloned()
            .collect()
    } else {
        Vec::new()
    };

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
                    Json::Str("src/tools/arith_derive/mont_calculus.rs".to_string()),
                ),
                ("present", Json::Bool(shared_text.is_some())),
                ("lines", Json::UInt(u::line_count(shared_text.as_deref()))),
                ("bytes", Json::UInt(u::byte_count(shared_text.as_deref()))),
                (
                    "sha256",
                    match u::digest(shared_text.as_deref()) {
                        Some(digest) => Json::Str(digest),
                        None => Json::Null,
                    },
                ),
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
        (
            "ocaml_bridge_support",
            Json::object([
                ("files", Json::Obj(bridges)),
                (
                    "shared_prefixed_suffixes",
                    Json::Arr(
                        shared_suffixes
                            .iter()
                            .map(|s| Json::Str(s.clone()))
                            .collect(),
                    ),
                ),
                (
                    "shared_prefixed_suffix_count",
                    Json::UInt(shared_suffixes.len() as u64),
                ),
            ]),
        ),
    ]))
}

const USAGE: &str =
    "usage: mont_calculus_metrics [-h] --base-ref BASE_REF --after-ref AFTER_REF [--out OUT]";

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
                        "mont_calculus_metrics: error: argument {arg}: expected one argument"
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
                    eprintln!("mont_calculus_metrics: error: unrecognized arguments: {arg}");
                    return 2;
                }
            }
        }
    }
    let (Some(base_ref), Some(after_ref)) = (base_ref, after_ref) else {
        eprintln!("{USAGE}");
        eprintln!("mont_calculus_metrics: error: the following arguments are required: --base-ref, --after-ref");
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
            eprintln!("mont_calculus_metrics: cannot write {out_path}: {error}");
            return 1;
        }
        println!("mont_calculus_metrics: wrote {out_path}");
    } else {
        print!("{text}");
    }
    0
}
