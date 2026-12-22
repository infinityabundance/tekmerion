//! Concrete semantic-model coverage report (T11.121.7).
//!
//! **Not on the verdict path.** Re-evaluates the committed XCII.772 sampled
//! mutation rows against the current native ARM concrete model without reading
//! any answer text or protected proof path. It records before/after supported
//! and evaluated counts, per-row refusal reasons, and (when evaluation is
//! enabled) the bounded mutation score table.

use std::fs;
use std::path::{Path, PathBuf};

use crate::tools::concrete_counterexample as cc;
use crate::tools::mutation_harness as mh;
use crate::tools::py_json::J;
use crate::tools::sampled_mutation as sm;
use crate::tools::sha256;

pub const SCHEMA: &str = "tekmerion.concrete-model-coverage/1";
pub const TASK: &str = "T11.121.7";
pub const DEFAULT_RESULTS_REL: &str = "research/experiments/xcii772/results.json";
pub const DEFAULT_REPORT_REL: &str =
    "research/receipts/t11_121_122-measurements/concrete_model_coverage.json";
pub const DEFAULT_MARKDOWN_REL: &str =
    "research/receipts/t11_121_122-measurements/concrete_model_coverage.md";
const FORBIDDEN_INPUT_FIELDS: [&str; 2] = ["answer_path", "answer_sha256"];

fn root_dir() -> PathBuf {
    std::env::var("TEKMERION_REPO_ROOT")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from(env!("CARGO_MANIFEST_DIR")))
}

fn jstr(value: &J, key: &str) -> Option<String> {
    value.get(key).and_then(J::as_str).map(str::to_string)
}

fn refusal_reason(value: &J) -> (String, String) {
    let Some(refusal) = value.get("refusal") else {
        return (String::new(), String::new());
    };
    (
        jstr(refusal, "reason").unwrap_or_default(),
        jstr(refusal, "detail").unwrap_or_default(),
    )
}

fn before_summary(row: &J) -> J {
    let instruction = row.get("instruction_mutation");
    let status = instruction
        .and_then(|v| jstr(v, "status"))
        .unwrap_or_else(|| "missing".to_string());
    let (reason, detail) = instruction
        .map(refusal_reason)
        .unwrap_or_else(|| ("instruction-mutation-missing".to_string(), String::new()));
    J::obj(vec![
        ("status", J::str(status)),
        ("refusal_reason", J::str(reason)),
        ("refusal_detail", J::str(detail)),
        (
            "mutants_generated",
            instruction
                .and_then(|v| v.get("mutants_generated"))
                .cloned()
                .unwrap_or(J::Null),
        ),
        (
            "killed",
            instruction
                .and_then(|v| v.get("killed"))
                .cloned()
                .unwrap_or(J::Null),
        ),
        (
            "survived",
            instruction
                .and_then(|v| v.get("survived"))
                .cloned()
                .unwrap_or(J::Null),
        ),
        (
            "mutation_score",
            instruction
                .and_then(|v| v.get("mutation_score"))
                .cloned()
                .unwrap_or(J::Null),
        ),
    ])
}

fn refused_with(reason: &str, detail: &str, compile_supported: bool, spec_supported: bool) -> J {
    J::obj(vec![
        ("status", J::str("refused")),
        (
            "refusal",
            J::obj(vec![("reason", J::str(reason)), ("detail", J::str(detail))]),
        ),
        ("compile_supported", J::bool(compile_supported)),
        ("spec_supported", J::bool(spec_supported)),
    ])
}

fn status_only(inputs: &J, statement_text: Option<&str>) -> J {
    let source_path = jstr(inputs, "source_path").unwrap_or_default();
    let source_abs = PathBuf::from(&source_path);
    if !source_abs.is_file() {
        return refused_with("source-missing", &source_path, false, false);
    }
    let pre = match sm::preprocess_source(&source_abs) {
        Ok(pre) => pre,
        Err(error) => {
            return refused_with(&error.reason, &error.detail, false, false);
        }
    };
    let (instructions, _) = match mh::extract_instructions(&pre.text) {
        Ok(value) => value,
        Err(error) => {
            return refused_with(
                "parser-refusal",
                &format!("{}: {}", error.reason, error.detail),
                false,
                false,
            );
        }
    };
    if let Err(error) = cc::compile_routine("probe", "arm", &instructions) {
        return refused_with(
            "concrete-model-unsupported",
            &format!("{}: {}", error.reason, error.detail),
            false,
            false,
        );
    }
    let Some(statement_text) = statement_text else {
        return refused_with("statement-missing", "", true, false);
    };
    let spec = match sm::derive_spec(statement_text) {
        Ok(spec) => spec,
        Err(error) => {
            return refused_with(&error.reason, &error.detail, true, false);
        }
    };
    if let Err(error) = sm::ConcreteSpecTask::new(&spec, &instructions, "probe") {
        return refused_with(&error.reason, &error.detail, true, false);
    }
    J::obj(vec![
        ("status", J::str("supported-unscored")),
        ("spec_kind", J::str(spec.kind)),
        ("instruction_count", J::int(instructions.len() as i64)),
        ("compile_supported", J::bool(true)),
        ("spec_supported", J::bool(true)),
    ])
}

fn after_summary(root: &Path, row: &J, statement_text: Option<&str>, evaluate: bool) -> J {
    let arch = jstr(row, "arch").unwrap_or_default();
    if arch != "arm" {
        return J::obj(vec![
            ("status", J::str("refused")),
            (
                "refusal",
                J::obj(vec![
                    ("reason", J::str("unsupported-arch-concrete-model")),
                    (
                        "detail",
                        J::str(format!(
                            "concrete_counterexample models arm only; {arch} row is refused, not counted as killed"
                        )),
                    ),
                ]),
            ),
        ]);
    }
    let inputs = row.get("inputs").cloned().unwrap_or(J::Null);
    // Filter out answer fields explicitly; this tool never opens answer texts.
    let mut filtered = Vec::new();
    if let J::Obj(members) = &inputs {
        for (key, value) in members {
            if FORBIDDEN_INPUT_FIELDS.contains(&key.as_str()) {
                continue;
            }
            filtered.push((key.clone(), value.clone()));
        }
    }
    let filtered = J::Obj(filtered);
    // Resolve relative paths against root; absolute fixture paths stay absolute.
    let mut adjusted = Vec::new();
    if let J::Obj(members) = &filtered {
        for (key, value) in members {
            if matches!(
                key.as_str(),
                "source_path" | "object_path" | "statement_path"
            ) {
                if let Some(text) = value.as_str() {
                    let path = root.join(text);
                    adjusted.push((key.clone(), J::str(path.to_string_lossy().into_owned())));
                    continue;
                }
            }
            adjusted.push((key.clone(), value.clone()));
        }
    }
    let filtered = J::Obj(adjusted);
    let support = status_only(&filtered, statement_text);
    let compile_supported = support
        .get("compile_supported")
        .and_then(J::as_bool)
        .unwrap_or(false);
    let spec_supported = support
        .get("spec_supported")
        .and_then(J::as_bool)
        .unwrap_or(false);
    if !evaluate {
        return support;
    }
    let entry = J::obj(vec![
        ("task", row.get("task").cloned().unwrap_or(J::Null)),
        ("arch", row.get("arch").cloned().unwrap_or(J::Null)),
        ("op", row.get("op").cloned().unwrap_or(J::Null)),
        (
            "query_path",
            jstr(&filtered, "statement_path")
                .map(J::str)
                .unwrap_or(J::Null),
        ),
    ]);
    let mut result = match sm::evaluate_instruction_mutation(&entry, statement_text, &filtered) {
        Ok(result) => result,
        Err(error) => J::obj(vec![
            ("status", J::str("refused")),
            (
                "refusal",
                J::obj(vec![
                    ("reason", J::str(error.reason)),
                    ("detail", J::str(error.detail)),
                ]),
            ),
        ]),
    };
    result.insert("compile_supported", J::bool(compile_supported));
    result.insert("spec_supported", J::bool(spec_supported));
    result
}

fn count_status(rows: &[J], wanted: &str) -> i64 {
    rows.iter()
        .filter(|row| jstr(row, "status").as_deref() == Some(wanted))
        .count() as i64
}

fn refusal_class_counts(rows: &[J]) -> J {
    let mut classes: std::collections::BTreeMap<String, i64> = std::collections::BTreeMap::new();
    for row in rows {
        if jstr(row, "status").as_deref() != Some("refused") {
            continue;
        }
        let reason = row
            .get("refusal_reason")
            .and_then(J::as_str)
            .map(str::to_string)
            .unwrap_or_else(|| refusal_reason(row).0);
        let reason = if reason.is_empty() {
            "unspecified".to_string()
        } else {
            reason
        };
        *classes.entry(reason).or_insert(0) += 1;
    }
    J::obj(
        classes
            .into_iter()
            .map(|(reason, count)| (reason, J::int(count)))
            .collect::<Vec<_>>(),
    )
}

fn aggregate(rows: &[J]) -> J {
    let mut mutants_generated = 0i64;
    let mut killed = 0i64;
    let mut survived = 0i64;
    let mut blocked = 0i64;
    for row in rows {
        mutants_generated += row
            .get("mutants_generated")
            .and_then(J::as_i64)
            .unwrap_or(0);
        killed += row.get("killed").and_then(J::as_i64).unwrap_or(0);
        survived += row.get("survived").and_then(J::as_i64).unwrap_or(0);
        blocked += row
            .get("blocked_evaluation")
            .and_then(J::as_i64)
            .unwrap_or(0);
    }
    let count_bool = |field: &str| -> i64 {
        rows.iter()
            .filter(|row| row.get(field).and_then(J::as_bool) == Some(true))
            .count() as i64
    };
    let denominator = killed + survived;
    J::obj(vec![
        ("rows_total", J::int(rows.len() as i64)),
        ("evaluated", J::int(count_status(rows, "evaluated"))),
        ("refused", J::int(count_status(rows, "refused"))),
        (
            "supported_unscored",
            J::int(count_status(rows, "supported-unscored")),
        ),
        ("compile_supported", J::int(count_bool("compile_supported"))),
        ("spec_supported", J::int(count_bool("spec_supported"))),
        ("mutants_generated", J::int(mutants_generated)),
        ("killed", J::int(killed)),
        ("survived", J::int(survived)),
        ("blocked_evaluation", J::int(blocked)),
        ("score_denominator", J::int(denominator)),
        (
            "mutation_score",
            J::str(if denominator > 0 {
                format!("{killed}/{denominator}")
            } else {
                "0/0".to_string()
            }),
        ),
        ("refusal_classes", refusal_class_counts(rows)),
    ])
}

pub fn build_report(root: &Path, results_path: &Path, evaluate: bool) -> Result<J, String> {
    let bytes = fs::read(results_path)
        .map_err(|error| format!("missing-input: {}: {error}", results_path.display()))?;
    let doc = crate::tools::py_json::parse(
        &String::from_utf8_lossy(&bytes),
        crate::tools::py_json::ParseOptions::relaxed(),
    )
    .map_err(|error| format!("{}: invalid JSON: {error:?}", results_path.display()))?;
    let rows = doc
        .get("rows")
        .and_then(J::as_arr)
        .ok_or_else(|| format!("{}: rows is not an array", results_path.display()))?
        .to_vec();
    let mut before_rows = Vec::new();
    let mut after_rows = Vec::new();
    let mut table = Vec::new();
    for row in &rows {
        let task = jstr(row, "task").unwrap_or_default();
        let arch = jstr(row, "arch").unwrap_or_default();
        let before = before_summary(row);
        let inputs = row.get("inputs").cloned().unwrap_or(J::Null);
        let statement_path_text = jstr(&inputs, "statement_path").unwrap_or_default();
        let statement_path = root.join(&statement_path_text);
        let statement_text = if statement_path_text.is_empty() {
            None
        } else {
            match mh::read_text_allowed(&statement_path) {
                Ok(text) => Some(text),
                Err(_) => None,
            }
        };
        let after = after_summary(root, row, statement_text.as_deref(), evaluate);
        let before_evaluated = before.get("status").and_then(J::as_str) == Some("evaluated");
        before_rows.push(J::obj(vec![
            ("task", J::str(task.clone())),
            ("arch", J::str(arch.clone())),
            ("status", before.get("status").cloned().unwrap_or(J::Null)),
            ("compile_supported", J::bool(before_evaluated)),
            ("spec_supported", J::bool(before_evaluated)),
            (
                "refusal",
                if let Some(reason) = before.get("refusal_reason").and_then(J::as_str) {
                    if reason.is_empty() {
                        J::Null
                    } else {
                        J::obj(vec![
                            ("reason", J::str(reason)),
                            (
                                "detail",
                                J::str(
                                    before
                                        .get("refusal_detail")
                                        .and_then(J::as_str)
                                        .unwrap_or(""),
                                ),
                            ),
                        ])
                    }
                } else {
                    J::Null
                },
            ),
            (
                "mutants_generated",
                before.get("mutants_generated").cloned().unwrap_or(J::Null),
            ),
            ("killed", before.get("killed").cloned().unwrap_or(J::Null)),
            (
                "survived",
                before.get("survived").cloned().unwrap_or(J::Null),
            ),
            (
                "mutation_score",
                before.get("mutation_score").cloned().unwrap_or(J::Null),
            ),
        ]));
        let after_reason = refusal_reason(&after).0;
        after_rows.push(J::obj(vec![
            ("task", J::str(task.clone())),
            ("arch", J::str(arch.clone())),
            ("status", after.get("status").cloned().unwrap_or(J::Null)),
            (
                "refusal_reason",
                if after_reason.is_empty() {
                    J::Null
                } else {
                    J::str(after_reason.clone())
                },
            ),
            ("refusal_detail", J::str(refusal_reason(&after).1)),
            (
                "mutants_generated",
                after.get("mutants_generated").cloned().unwrap_or(J::Null),
            ),
            ("killed", after.get("killed").cloned().unwrap_or(J::Null)),
            (
                "survived",
                after.get("survived").cloned().unwrap_or(J::Null),
            ),
            (
                "blocked_evaluation",
                after.get("blocked_evaluation").cloned().unwrap_or(J::Null),
            ),
            (
                "mutation_score",
                after.get("mutation_score").cloned().unwrap_or(J::Null),
            ),
            (
                "baseline_status",
                after
                    .get("baseline")
                    .and_then(|b| b.get("status"))
                    .cloned()
                    .unwrap_or(J::Null),
            ),
            (
                "compile_supported",
                after
                    .get("compile_supported")
                    .cloned()
                    .unwrap_or(J::bool(false)),
            ),
            (
                "spec_supported",
                after
                    .get("spec_supported")
                    .cloned()
                    .unwrap_or(J::bool(false)),
            ),
        ]));
        table.push(J::obj(vec![
            ("task", J::str(task.clone())),
            ("arch", J::str(arch)),
            (
                "before_status",
                before.get("status").cloned().unwrap_or(J::Null),
            ),
            (
                "before_mutation_score",
                before.get("mutation_score").cloned().unwrap_or(J::Null),
            ),
            (
                "after_status",
                after.get("status").cloned().unwrap_or(J::Null),
            ),
            (
                "after_mutation_score",
                after.get("mutation_score").cloned().unwrap_or(J::Null),
            ),
            (
                "after_mutants_generated",
                after.get("mutants_generated").cloned().unwrap_or(J::Null),
            ),
            (
                "after_killed",
                after.get("killed").cloned().unwrap_or(J::Null),
            ),
            (
                "after_survived",
                after.get("survived").cloned().unwrap_or(J::Null),
            ),
            (
                "after_refusal_reason",
                if after_reason.is_empty() {
                    J::Null
                } else {
                    J::str(after_reason)
                },
            ),
        ]));
    }
    let before_aggregate = aggregate(&before_rows);
    let after_aggregate = aggregate(&after_rows);
    Ok(J::obj(vec![
        ("schema", J::str(SCHEMA)),
        ("task", J::str(TASK)),
        (
            "scope",
            J::str(
                "Re-evaluates the committed XCII.772 sampled rows against the native straight-line ARM concrete model. Answer paths and protected proof paths are never opened; statements and sources are read only through the mutation-harness path guard. proves_correct is always false; this is a bounded concrete oracle, not a proof.",
            ),
        ),
        (
            "results_source",
            J::str(results_path.to_string_lossy().into_owned()),
        ),
        ("results_sha256", J::str(sha256::hex(&bytes))),
        ("evaluate", J::bool(evaluate)),
        (
            "model_mnemonics",
            J::Arr(
                cc::SUPPORTED_MNEMONICS
                    .iter()
                    .map(|m| J::str(*m))
                    .collect(),
            ),
        ),
        ("before", before_aggregate),
        ("after", after_aggregate),
        ("rows_before", J::Arr(before_rows)),
        ("rows_after", J::Arr(after_rows)),
        ("score_table", J::Arr(table)),
    ]))
}

pub fn render_markdown(report: &J) -> String {
    let mut out = String::new();
    out.push_str("# T11.121.7 concrete semantic-model coverage report\n\n");
    out.push_str("Generated deterministically by `concrete_model_coverage`. Bounded concrete oracle only; `proves_correct=false`.\n\n");
    for key in ["before", "after"] {
        if let Some(section) = report.get(key) {
            out.push_str(&format!("## {key}\n\n"));
            for field in [
                "rows_total",
                "evaluated",
                "refused",
                "supported_unscored",
                "compile_supported",
                "spec_supported",
                "mutants_generated",
                "killed",
                "survived",
                "blocked_evaluation",
                "score_denominator",
                "mutation_score",
            ] {
                if let Some(value) = section.get(field) {
                    out.push_str(&format!("- `{field}`: {}\n", value.py_str()));
                }
            }
            if let Some(classes) = section.get("refusal_classes") {
                out.push_str("- `refusal_classes`:\n");
                if let J::Obj(members) = classes {
                    for (reason, count) in members {
                        out.push_str(&format!("  - `{reason}`: {}\n", count.py_str()));
                    }
                }
            }
            out.push('\n');
        }
    }
    out.push_str("## Per-row score table\n\n");
    out.push_str("| task | arch | before | before score | after | after score | mutants | killed | survived | after refusal |\n|---|---|---|---|---|---|---:|---:|---:|---|\n");
    if let Some(rows) = report.get("score_table").and_then(J::as_arr) {
        for row in rows {
            let cell = |key: &str| -> String {
                row.get(key)
                    .map(|v| v.py_str())
                    .unwrap_or_else(|| "null".to_string())
            };
            out.push_str(&format!(
                "| `{}` | {} | {} | {} | {} | {} | {} | {} | {} | {} |\n",
                cell("task"),
                cell("arch"),
                cell("before_status"),
                cell("before_mutation_score"),
                cell("after_status"),
                cell("after_mutation_score"),
                cell("after_mutants_generated"),
                cell("after_killed"),
                cell("after_survived"),
                cell("after_refusal_reason")
            ));
        }
    }
    out
}

fn write_file(path: &Path, content: &str) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent).map_err(|e| format!("{}: {e}", parent.display()))?;
        }
    }
    fs::write(path, content).map_err(|e| format!("{}: {e}", path.display()))
}

pub fn run_cli(argv: &[String]) -> i32 {
    let mut root = root_dir();
    let mut results = root.join(DEFAULT_RESULTS_REL);
    let mut out: Option<PathBuf> = None;
    let mut markdown: Option<PathBuf> = None;
    let mut evaluate = true;
    let mut json_stdout = false;
    let mut index = 0usize;
    while index < argv.len() {
        match argv[index].as_str() {
            "--root" => {
                let Some(value) = argv.get(index + 1) else {
                    eprintln!("concrete_model_coverage: --root needs a value");
                    return 2;
                };
                root = PathBuf::from(value);
                results = root.join(DEFAULT_RESULTS_REL);
                index += 2;
            }
            "--results" => {
                let Some(value) = argv.get(index + 1) else {
                    eprintln!("concrete_model_coverage: --results needs a value");
                    return 2;
                };
                results = PathBuf::from(value);
                index += 2;
            }
            "--out" => {
                let Some(value) = argv.get(index + 1) else {
                    eprintln!("concrete_model_coverage: --out needs a value");
                    return 2;
                };
                out = Some(PathBuf::from(value));
                index += 2;
            }
            "--markdown" => {
                let Some(value) = argv.get(index + 1) else {
                    eprintln!("concrete_model_coverage: --markdown needs a value");
                    return 2;
                };
                markdown = Some(PathBuf::from(value));
                index += 2;
            }
            "--no-evaluate" => {
                evaluate = false;
                index += 1;
            }
            "--json" => {
                json_stdout = true;
                index += 1;
            }
            "-h" | "--help" => {
                println!("usage: concrete_model_coverage [--root DIR] [--results PATH] [--out PATH] [--markdown PATH] [--no-evaluate] [--json]");
                return 0;
            }
            other => {
                eprintln!("concrete_model_coverage: unknown argument {other}");
                return 2;
            }
        }
    }
    let report = match build_report(&root, &results, evaluate) {
        Ok(report) => report,
        Err(error) => {
            eprintln!("concrete_model_coverage: error: {error}");
            return 1;
        }
    };
    let json_text = format!("{}\n", report.dumps_pretty(2, true, true));
    let md_text = render_markdown(&report);
    if let Some(path) = &out {
        if let Err(error) = write_file(path, &json_text) {
            eprintln!("concrete_model_coverage: {error}");
            return 1;
        }
        println!("concrete_model_coverage: wrote {}", path.display());
    }
    if let Some(path) = &markdown {
        if let Err(error) = write_file(path, &md_text) {
            eprintln!("concrete_model_coverage: {error}");
            return 1;
        }
        println!("concrete_model_coverage: wrote {}", path.display());
    }
    if json_stdout || (out.is_none() && markdown.is_none()) {
        print!("{json_text}");
    }
    let after = report.get("after");
    let evaluated = after
        .and_then(|a| a.get("evaluated"))
        .and_then(J::as_i64)
        .unwrap_or(0);
    let refused = after
        .and_then(|a| a.get("refused"))
        .and_then(J::as_i64)
        .unwrap_or(0);
    let score = after
        .and_then(|a| a.get("mutation_score"))
        .and_then(J::as_str)
        .unwrap_or("0/0");
    println!(
        "concrete_model_coverage: rows=48 evaluated={evaluated} refused={refused} score={score}"
    );
    0
}
