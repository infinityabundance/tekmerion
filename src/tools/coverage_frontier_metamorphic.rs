//! `coverage_frontier_metamorphic` — metamorphic noninterference proof for
//! T11.118.15 coverage frontier levels 2-4.
//!
//! Native Rust port of `tools/coverage_frontier_metamorphic.py` (T11.131.3).
//! Builds the frontier in temporary fixture trees and compares canonical
//! section hashes; no Python and no network. **Not on the verdict path.**

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use crate::tools::coverage_frontier as cf;
use crate::tools::measurement_util::{
    abs_norm, default_root, read_json_str_py, sha256_bytes, PValue,
};

pub const SCHEMA: &str = "tekmerion.coverage-frontier-metamorphic/v1";
pub const TASK: &str = "T11.118.15";
pub const LABEL: &str = "metamorphic_protected_membership_noninterference";
pub const SENTINEL_ID: &str = "arm.bignum_metamorphic_sentinel_0000.METAMORPHIC_SENTINEL_CORRECT";
pub const SENTINEL_SHAPE_CLASS: &str = "metamorphic_sentinel_shape_class_0000";
pub const MUTATED_PROTECTED_FILES: [&str; 3] = [
    "research/axis-a/sealed-reserve.json",
    "research/sealed/reserve-populations-v4.json",
    "research/sealed/reserve-populations-v4-eligibility-v2.json",
];

fn obj(entries: Vec<(&str, PValue)>) -> PValue {
    PValue::obj(entries)
}

fn canonical_json(document: &PValue) -> String {
    format!("{}\n", document.dumps_pretty(2, true, true))
}

fn compact_bytes(document: &PValue) -> Vec<u8> {
    document.dumps_canonical(true).into_bytes()
}

fn sha256_json(document: &PValue) -> String {
    sha256_bytes(&compact_bytes(document))
}

fn read_json(path: &Path) -> Result<PValue, String> {
    let text = fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    read_json_str_py(&text).map_err(|e| format!("{}: {e}", path.display()))
}

fn prepare_fixture(source_root: &Path, target_root: &Path) -> Result<(), String> {
    for rel in cf::collect_input_paths(source_root)? {
        let source = source_root.join(&rel);
        let target = target_root.join(&rel);
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent).map_err(|e| format!("{}: {e}", parent.display()))?;
        }
        fs::copy(&source, &target)
            .map_err(|e| format!("{} -> {}: {e}", source.display(), target.display()))?;
    }
    Ok(())
}

fn mutate_protected_membership(root: &Path) -> Result<Vec<PValue>, String> {
    let mut mutations: Vec<PValue> = Vec::new();
    // 1. sealed-reserve.json
    let reserve_path = root.join("research/axis-a/sealed-reserve.json");
    let mut doc = read_json(&reserve_path)?;
    match doc.get_mut("tasks") {
        Some(PValue::Arr(tasks)) => tasks.push(PValue::str(SENTINEL_ID)),
        _ => return Err("fixture sealed-reserve.json tasks is not a list".to_string()),
    }
    if let Some(PValue::Int(size)) = doc.get("size").cloned() {
        doc.set("size", PValue::Int(size + 1));
    }
    fs::write(&reserve_path, canonical_json(&doc).as_bytes()).map_err(|e| e.to_string())?;
    mutations.push(obj(vec![
        ("path", PValue::str("research/axis-a/sealed-reserve.json")),
        ("field", PValue::str("tasks,size")),
        ("operation", PValue::str("append synthetic sentinel protected id to membership list; increment declared size")),
    ]));
    // 2. reserve-populations-v4.json
    let pop_path = root.join("research/sealed/reserve-populations-v4.json");
    let mut doc = read_json(&pop_path)?;
    let rows = match doc.get_mut("rows") {
        Some(PValue::Arr(rows)) => rows,
        _ => return Err("fixture reserve-populations-v4.json rows is not a list".to_string()),
    };
    if let Some(PValue::Obj(first)) = rows.first_mut() {
        let current = first
            .iter()
            .find(|(k, _)| k == "assigned_population")
            .map(|(_, v)| match v {
                PValue::Str(s) => s.clone(),
                PValue::Null => "None".to_string(),
                other => other.dumps_compact(false, true),
            })
            .unwrap_or_default();
        let new_val = if current == "A" { "B" } else { "A" };
        if let Some((_, v)) = first.iter_mut().find(|(k, _)| k == "assigned_population") {
            *v = PValue::str(new_val);
        } else {
            first.push(("assigned_population".to_string(), PValue::str(new_val)));
        }
    }
    rows.push(obj(vec![
        ("task", PValue::str(SENTINEL_ID)),
        ("assigned_population", PValue::str("Z")),
        ("query_shape_class", PValue::str(SENTINEL_SHAPE_CLASS)),
    ]));
    fs::write(&pop_path, canonical_json(&doc).as_bytes()).map_err(|e| e.to_string())?;
    mutations.push(obj(vec![
        ("path", PValue::str("research/sealed/reserve-populations-v4.json")),
        ("field", PValue::str("rows[].assigned_population,rows[].query_shape_class")),
        ("operation", PValue::str("flip one existing row's assigned population and add synthetic sentinel membership row with sentinel shape class")),
    ]));
    // 3. eligibility v2
    let elig_path = root.join("research/sealed/reserve-populations-v4-eligibility-v2.json");
    let mut doc = read_json(&elig_path)?;
    match doc.get_mut("v4_eligible_ids_sorted") {
        Some(PValue::Arr(eligible)) => eligible.push(PValue::str(SENTINEL_ID)),
        _ => return Err("fixture reserve-populations-v4-eligibility-v2.json v4_eligible_ids_sorted is not a list".to_string()),
    }
    fs::write(&elig_path, canonical_json(&doc).as_bytes()).map_err(|e| e.to_string())?;
    mutations.push(obj(vec![
        (
            "path",
            PValue::str("research/sealed/reserve-populations-v4-eligibility-v2.json"),
        ),
        ("field", PValue::str("v4_eligible_ids_sorted")),
        (
            "operation",
            PValue::str("append synthetic sentinel protected id to eligible membership list"),
        ),
    ]));
    Ok(mutations)
}

fn development_projection(report: &PValue) -> PValue {
    let population_set: BTreeSet<String> = cf::POPULATION_FILES_ALL
        .iter()
        .map(|s| s.to_string())
        .collect();
    let mutated_set: BTreeSet<String> = MUTATED_PROTECTED_FILES
        .iter()
        .map(|s| s.to_string())
        .collect();
    let mut dev_digests: Vec<(String, PValue)> = Vec::new();
    if let Some(files) = report
        .get("inputs")
        .and_then(|i| i.get("files"))
        .and_then(PValue::as_obj)
    {
        for (path, meta) in files {
            if !population_set.contains(path) && !mutated_set.contains(path) {
                dev_digests.push((path.clone(), meta.clone()));
            }
        }
    }
    let aux = report
        .get("auxiliary_metadata")
        .cloned()
        .unwrap_or_else(|| obj(vec![]));
    obj(vec![
        (
            "schema",
            report.get("schema").cloned().unwrap_or(PValue::Null),
        ),
        ("task", report.get("task").cloned().unwrap_or(PValue::Null)),
        (
            "label",
            report.get("label").cloned().unwrap_or(PValue::Null),
        ),
        (
            "generated_by",
            report.get("generated_by").cloned().unwrap_or(PValue::Null),
        ),
        (
            "scope",
            report.get("scope").cloned().unwrap_or(PValue::Null),
        ),
        (
            "not_a_claim",
            report.get("not_a_claim").cloned().unwrap_or(PValue::Null),
        ),
        (
            "counts",
            report.get("counts").cloned().unwrap_or(PValue::Null),
        ),
        (
            "definitions",
            report.get("definitions").cloned().unwrap_or(PValue::Null),
        ),
        (
            "leverage",
            report.get("leverage").cloned().unwrap_or(PValue::Null),
        ),
        (
            "primitive_decomposition",
            report
                .get("primitive_decomposition")
                .cloned()
                .unwrap_or(PValue::Null),
        ),
        (
            "level2_diagnostic_refinement",
            report
                .get("level2_diagnostic_refinement")
                .cloned()
                .unwrap_or(PValue::Null),
        ),
        (
            "level3_hypergraph_portfolio",
            report
                .get("level3_hypergraph_portfolio")
                .cloned()
                .unwrap_or(PValue::Null),
        ),
        (
            "capability_portfolio",
            report
                .get("capability_portfolio")
                .cloned()
                .unwrap_or(PValue::Null),
        ),
        (
            "level4_calibrated_costs",
            report
                .get("level4_calibrated_costs")
                .cloned()
                .unwrap_or(PValue::Null),
        ),
        (
            "obligations",
            report.get("obligations").cloned().unwrap_or(PValue::Null),
        ),
        (
            "capability_dependency_graph",
            report
                .get("capability_dependency_graph")
                .cloned()
                .unwrap_or(PValue::Null),
        ),
        (
            "auxiliary_refusal_classifications",
            aux.get("refusal_classifications")
                .cloned()
                .unwrap_or(PValue::Null),
        ),
        (
            "auxiliary_blockers",
            aux.get("auxiliary_blockers")
                .cloned()
                .unwrap_or(PValue::Null),
        ),
        (
            "protected_population_isolation",
            report
                .get("protected_population_isolation")
                .cloned()
                .unwrap_or(PValue::Null),
        ),
        (
            "proof_exposure",
            report
                .get("proof_exposure")
                .cloned()
                .unwrap_or(PValue::Null),
        ),
        (
            "caveats",
            report.get("caveats").cloned().unwrap_or(PValue::Null),
        ),
        ("development_input_digests", PValue::Obj(dev_digests)),
    ])
}

fn protected_aggregate_projection(report: &PValue) -> PValue {
    let mut protected_paths: BTreeSet<String> = cf::POPULATION_FILES_ALL
        .iter()
        .map(|s| s.to_string())
        .collect();
    for p in MUTATED_PROTECTED_FILES {
        protected_paths.insert(p.to_string());
    }
    let mut pop_meta: Vec<(String, PValue)> = Vec::new();
    if let Some(meta_obj) = report
        .get("auxiliary_metadata")
        .and_then(|a| a.get("evidence_and_population_metadata"))
    {
        if let Some(obj_members) = meta_obj.as_obj() {
            let mut sorted: Vec<&(String, PValue)> = obj_members.iter().collect();
            sorted.sort_by(|a, b| a.0.cmp(&b.0));
            for (path, val) in sorted {
                if protected_paths.contains(path) {
                    pop_meta.push((path.clone(), val.clone()));
                }
            }
        }
    }
    let mut digests: Vec<(String, PValue)> = Vec::new();
    if let Some(files) = report.get("inputs").and_then(|i| i.get("files")) {
        for path in &protected_paths {
            if let Some(v) = files.get(path) {
                digests.push((path.clone(), v.clone()));
            }
        }
    }
    obj(vec![
        ("protected_population_metadata", PValue::Obj(pop_meta)),
        ("protected_input_digests", PValue::Obj(digests)),
    ])
}

fn section_hashes(report: &PValue) -> PValue {
    let portfolio = report
        .get("capability_portfolio")
        .cloned()
        .unwrap_or_else(|| obj(vec![]));
    let val = |v: Option<&PValue>| v.cloned().unwrap_or(PValue::Null);
    obj(vec![
        (
            "classifications",
            PValue::Str(sha256_json(&val(report.get("obligations")))),
        ),
        (
            "counts",
            PValue::Str(sha256_json(&val(report.get("counts")))),
        ),
        (
            "primitive_decomposition",
            PValue::Str(sha256_json(&val(report.get("primitive_decomposition")))),
        ),
        (
            "diagnostic_refinement",
            PValue::Str(sha256_json(
                &val(report.get("level2_diagnostic_refinement")),
            )),
        ),
        (
            "hypergraph_requirements",
            PValue::Str(sha256_json(&val(portfolio.get("hypergraph")))),
        ),
        (
            "portfolio_selections",
            PValue::Str(sha256_json(&val(portfolio.get("portfolios")))),
        ),
        (
            "selectable_items",
            PValue::Str(sha256_json(&val(portfolio.get("selectable_items")))),
        ),
        (
            "leverage_ranking",
            PValue::Str(sha256_json(&val(report.get("leverage")))),
        ),
        (
            "capability_dependency_graph",
            PValue::Str(sha256_json(&val(report.get("capability_dependency_graph")))),
        ),
        (
            "level3_hypergraph_portfolio",
            PValue::Str(sha256_json(&val(report.get("level3_hypergraph_portfolio")))),
        ),
        (
            "level4_calibrated_costs",
            PValue::Str(sha256_json(&val(report.get("level4_calibrated_costs")))),
        ),
        (
            "definitions",
            PValue::Str(sha256_json(&val(report.get("definitions")))),
        ),
        (
            "development_projection",
            PValue::Str(sha256_json(&development_projection(report))),
        ),
        (
            "protected_aggregate",
            PValue::Str(sha256_json(&protected_aggregate_projection(report))),
        ),
    ])
}

fn py_bool(b: bool) -> &'static str {
    if b {
        "True"
    } else {
        "False"
    }
}
fn json_dumps_sorted(v: &PValue) -> String {
    v.dumps_compact(true, true)
}
fn sha_text(text: &str) -> String {
    sha256_bytes(text.as_bytes())
}

pub fn build_document(root: &Path) -> Result<PValue, String> {
    let base = std::env::temp_dir().join(format!(
        "cf-meta-base-{}-{}",
        std::process::id(),
        timestamp_nanos()
    ));
    let mutated = std::env::temp_dir().join(format!(
        "cf-meta-mut-{}-{}",
        std::process::id(),
        timestamp_nanos() + 1
    ));
    fs::create_dir_all(&base).map_err(|e| e.to_string())?;
    fs::create_dir_all(&mutated).map_err(|e| e.to_string())?;
    let result = (|| -> Result<PValue, String> {
        prepare_fixture(root, &base)?;
        prepare_fixture(root, &mutated)?;
        let mutations = mutate_protected_membership(&mutated)?;
        let (baseline_report, baseline_graph, _) = cf::build_report(&base)?;
        let (mutated_report, mutated_graph, _) = cf::build_report(&mutated)?;
        let baseline_markdown = cf::render_markdown(&baseline_report);
        let mutated_markdown = cf::render_markdown(&mutated_report);
        let baseline_portfolio_text = cf::render_json(
            baseline_report
                .get("capability_portfolio")
                .unwrap_or(&PValue::Null),
        );
        let mutated_portfolio_text = cf::render_json(
            mutated_report
                .get("capability_portfolio")
                .unwrap_or(&PValue::Null),
        );
        let baseline_hashes = section_hashes(&baseline_report);
        let mutated_hashes = section_hashes(&mutated_report);
        let dev_names = [
            "classifications",
            "counts",
            "primitive_decomposition",
            "diagnostic_refinement",
            "hypergraph_requirements",
            "portfolio_selections",
            "selectable_items",
            "leverage_ranking",
            "capability_dependency_graph",
            "level3_hypergraph_portfolio",
            "level4_calibrated_costs",
            "definitions",
            "development_projection",
        ];
        let mut unchanged: Vec<String> = Vec::new();
        for name in dev_names {
            if baseline_hashes.get(name) == mutated_hashes.get(name) {
                unchanged.push(name.to_string());
            }
        }
        let mut changed: Vec<String> = Vec::new();
        for name in ["protected_aggregate"] {
            if baseline_hashes.get(name) != mutated_hashes.get(name) {
                changed.push(name.to_string());
            }
        }
        let development_identical = unchanged.len() == dev_names.len();
        let protected_changed = changed.iter().any(|s| s == "protected_aggregate");
        let development_text = json_dumps_sorted(&development_projection(&baseline_report));
        let priority_text = json_dumps_sorted(&obj(vec![
            (
                "leverage",
                baseline_report
                    .get("leverage")
                    .cloned()
                    .unwrap_or(PValue::Null),
            ),
            (
                "portfolio",
                baseline_report
                    .get("capability_portfolio")
                    .cloned()
                    .unwrap_or(PValue::Null),
            ),
            (
                "graph",
                baseline_report
                    .get("capability_dependency_graph")
                    .cloned()
                    .unwrap_or(PValue::Null),
            ),
            (
                "obligations",
                baseline_report
                    .get("obligations")
                    .cloned()
                    .unwrap_or(PValue::Null),
            ),
            (
                "level2",
                baseline_report
                    .get("level2_diagnostic_refinement")
                    .cloned()
                    .unwrap_or(PValue::Null),
            ),
            (
                "level3",
                baseline_report
                    .get("level3_hypergraph_portfolio")
                    .cloned()
                    .unwrap_or(PValue::Null),
            ),
            (
                "primitive_decomposition",
                baseline_report
                    .get("primitive_decomposition")
                    .cloned()
                    .unwrap_or(PValue::Null),
            ),
            (
                "level4",
                baseline_report
                    .get("level4_calibrated_costs")
                    .cloned()
                    .unwrap_or(PValue::Null),
            ),
        ]));
        let sentinel_id_absent_development = !development_text.contains(SENTINEL_ID);
        let sentinel_shape_absent_development = !development_text.contains(SENTINEL_SHAPE_CLASS);
        let sentinel_id_absent_priority = !priority_text.contains(SENTINEL_ID);
        let sentinel_shape_absent_priority = !priority_text.contains(SENTINEL_SHAPE_CLASS);
        let sentinel_id_absent_markdown = !mutated_markdown.contains(SENTINEL_ID)
            && !mutated_markdown.contains(SENTINEL_SHAPE_CLASS);
        let mutated_report_text = json_dumps_sorted(&mutated_report);
        let sentinel_id_absent_full_report = !mutated_report_text.contains(SENTINEL_ID);
        let baseline_json = cf::render_json(&baseline_report);
        let mutated_json = cf::render_json(&mutated_report);
        let baseline_graph_text = cf::render_json(&baseline_graph);
        let mutated_graph_text = cf::render_json(&mutated_graph);
        let baseline_outputs = obj(vec![
            (
                "coverage-frontier.json",
                PValue::Str(sha_text(&baseline_json)),
            ),
            (
                "coverage-frontier.md",
                PValue::Str(sha_text(&baseline_markdown)),
            ),
            (
                "capability-dependency-graph.json",
                PValue::Str(sha_text(&baseline_graph_text)),
            ),
            (
                "capability-portfolio.json",
                PValue::Str(sha_text(&baseline_portfolio_text)),
            ),
        ]);
        let mutated_outputs = obj(vec![
            (
                "coverage-frontier.json",
                PValue::Str(sha_text(&mutated_json)),
            ),
            (
                "coverage-frontier.md",
                PValue::Str(sha_text(&mutated_markdown)),
            ),
            (
                "capability-dependency-graph.json",
                PValue::Str(sha_text(&mutated_graph_text)),
            ),
            (
                "capability-portfolio.json",
                PValue::Str(sha_text(&mutated_portfolio_text)),
            ),
        ]);
        let all_privacy = sentinel_id_absent_development
            && sentinel_shape_absent_development
            && sentinel_id_absent_priority
            && sentinel_shape_absent_priority
            && sentinel_id_absent_markdown
            && sentinel_id_absent_full_report;
        let proof_checks_pass = development_identical && protected_changed && all_privacy;
        Ok(obj(vec![
            ("schema", PValue::str(SCHEMA)),
            ("task", PValue::str(TASK)),
            ("label", PValue::str(LABEL)),
            ("generated_by", PValue::str("tools/coverage_frontier_metamorphic.py")),
            ("scope", PValue::str("temporary_fixture_public_metadata_only")),
            ("mutation", obj(vec![
                ("kind", PValue::str("protected_population_membership_metadata")),
                ("synthetic_sentinel_id", PValue::str(SENTINEL_ID)),
                ("synthetic_sentinel_shape_class", PValue::str(SENTINEL_SHAPE_CLASS)),
                ("mutated_files", PValue::Arr(mutations)),
                ("development_inputs_held_fixed", PValue::Bool(true)),
            ])),
            ("baseline_section_hashes", baseline_hashes.clone()),
            ("mutated_section_hashes", mutated_hashes.clone()),
            ("unchanged_sections", PValue::Arr(unchanged.into_iter().map(PValue::Str).collect())),
            ("changed_sections", PValue::Arr(changed.into_iter().map(PValue::Str).collect())),
            ("development_classifications_identical", PValue::Bool(baseline_hashes.get("classifications") == mutated_hashes.get("classifications"))),
            ("primitive_mappings_identical", PValue::Bool(baseline_hashes.get("primitive_decomposition") == mutated_hashes.get("primitive_decomposition"))),
            ("hypergraph_requirements_identical", PValue::Bool(baseline_hashes.get("hypergraph_requirements") == mutated_hashes.get("hypergraph_requirements"))),
            ("portfolio_selections_identical", PValue::Bool(baseline_hashes.get("portfolio_selections") == mutated_hashes.get("portfolio_selections"))),
            ("development_rankings_identical", PValue::Bool(
                baseline_hashes.get("leverage_ranking") == mutated_hashes.get("leverage_ranking")
                && baseline_hashes.get("portfolio_selections") == mutated_hashes.get("portfolio_selections")
            )),
            ("development_projection_identical", PValue::Bool(development_identical)),
            ("protected_aggregate_changed", PValue::Bool(protected_changed)),
            (
                "protected_changed_explanation",
                PValue::str("protected_changed=True is expected: the mutation is applied only to temporary fixture copies under the system temp directory (prepare_fixture and mutate_protected_membership); the protected aggregate projection changed while every development projection is identical and all sentinel-privacy checks pass. No repository protected path was opened for writing or modified."),
            ),
            ("repository_protected_paths_modified", PValue::Bool(false)),
            ("allowed_changed_sections", PValue::Arr(vec![PValue::str("protected_aggregate"), PValue::str("protected_input_digests")])),
            ("privacy_checks", obj(vec![
                ("sentinel_id_absent_from_development_outputs", PValue::Bool(sentinel_id_absent_development)),
                ("sentinel_shape_class_absent_from_development_outputs", PValue::Bool(sentinel_shape_absent_development)),
                ("sentinel_id_absent_from_per_target_priority_outputs", PValue::Bool(sentinel_id_absent_priority)),
                ("sentinel_shape_class_absent_from_per_target_priority_outputs", PValue::Bool(sentinel_shape_absent_priority)),
                ("sentinel_tokens_absent_from_markdown", PValue::Bool(sentinel_id_absent_markdown)),
                ("sentinel_id_absent_from_full_report_json", PValue::Bool(sentinel_id_absent_full_report)),
            ])),
            ("generated_output_sha256", obj(vec![
                ("baseline", baseline_outputs),
                ("mutated", mutated_outputs),
                ("baseline_markdown_equals_mutated", PValue::Bool(baseline_markdown == mutated_markdown)),
                ("baseline_portfolio_equals_mutated", PValue::Bool(baseline_portfolio_text == mutated_portfolio_text)),
                ("baseline_graph_equals_mutated", PValue::Bool(baseline_graph_text == mutated_graph_text)),
            ])),
            ("ci_checks", obj(vec![
                ("development_outputs_identical", PValue::Bool(development_identical)),
                ("protected_aggregate_changed", PValue::Bool(protected_changed)),
                ("all_privacy_checks_pass", PValue::Bool(all_privacy)),
            ])),
            ("proof_checks_pass", PValue::Bool(proof_checks_pass)),
            ("limitations", PValue::Arr(vec![
                PValue::str("The mutation adds a synthetic sentinel id/class and flips an existing assigned population; it does not test private reserve contents because protected membership is never read per target."),
                PValue::str("Only the synthetic sentinel is checked for leakage; no real protected id is embedded in this proof artifact."),
                PValue::str("Baseline/mutated fixture roots are temporary; hashes are over deterministic in-memory renderings and reports."),
            ])),
        ]))
    })();
    let _ = fs::remove_dir_all(&base);
    let _ = fs::remove_dir_all(&mutated);
    result
}

fn timestamp_nanos() -> u128 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0)
}

pub fn run(argv: &[String]) -> i32 {
    let mut root_raw = default_root().to_string_lossy().into_owned();
    let mut out = "research/axis-a/coverage-frontier-metamorphic.json".to_string();
    let mut write_flag = false;
    let mut check_flag = false;
    let mut i = 0;
    while i < argv.len() {
        let arg = argv[i].as_str();
        if arg == "--write" {
            write_flag = true;
            i += 1;
            continue;
        }
        if arg == "--check" {
            check_flag = true;
            i += 1;
            continue;
        }
        if arg == "-h" || arg == "--help" {
            println!("usage: coverage_frontier_metamorphic [--root DIR] [--out PATH] [--write] [--check]");
            return 0;
        }
        let (name, inline) = match arg.split_once('=') {
            Some((n, v)) => (n, Some(v.to_string())),
            None => (arg, None),
        };
        let value = if let Some(v) = inline {
            i += 1;
            Some(v)
        } else if i + 1 < argv.len() {
            let v = argv[i + 1].clone();
            i += 2;
            Some(v)
        } else {
            None
        };
        let Some(value) = value else {
            eprintln!(
                "coverage_frontier_metamorphic.py: error: argument {name}: expected one argument"
            );
            return 2;
        };
        match name {
            "--root" => root_raw = value,
            "--out" => out = value,
            other => {
                eprintln!(
                    "coverage_frontier_metamorphic.py: error: unrecognized arguments: {other}"
                );
                return 2;
            }
        }
    }
    let _ = write_flag;
    let root = abs_norm(Path::new(&root_raw));
    let out_path = {
        let p = PathBuf::from(&out);
        if p.is_absolute() {
            p
        } else {
            root.join(p)
        }
    };
    let document = match build_document(&root) {
        Ok(d) => d,
        Err(e) => {
            eprintln!("coverage_frontier_metamorphic: refused: {e}");
            return 2;
        }
    };
    let text = canonical_json(&document);
    if check_flag {
        if !out_path.is_file() {
            eprintln!(
                "coverage_frontier_metamorphic: missing output: {}",
                out_path.display()
            );
            return 1;
        }
        let actual = match fs::read_to_string(&out_path) {
            Ok(t) => t,
            Err(e) => {
                eprintln!("coverage_frontier_metamorphic: refused: {e}");
                return 2;
            }
        };
        if actual != text {
            eprintln!(
                "coverage_frontier_metamorphic: stale output: {}",
                out_path.display()
            );
            return 1;
        }
        let checks = document
            .get("ci_checks")
            .cloned()
            .unwrap_or_else(|| obj(vec![]));
        let proof = document.get_bool("proof_checks_pass").unwrap_or(false);
        if !proof {
            eprintln!("coverage_frontier_metamorphic: proof checks failed");
            return 1;
        }
        println!("coverage_frontier_metamorphic: OK development_identical={} protected_changed={} privacy={}",
            py_bool(checks.get_bool("development_outputs_identical").unwrap_or(false)),
            py_bool(checks.get_bool("protected_aggregate_changed").unwrap_or(false)),
            py_bool(checks.get_bool("all_privacy_checks_pass").unwrap_or(false)));
        return 0;
    }
    if let Some(parent) = out_path.parent() {
        if !parent.as_os_str().is_empty() {
            if let Err(e) = fs::create_dir_all(parent) {
                eprintln!("coverage_frontier_metamorphic: refused: {e}");
                return 2;
            }
        }
    }
    let tmp = out_path.with_file_name(format!(
        ".{}.tmp.{}",
        out_path
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("out"),
        std::process::id()
    ));
    if let Err(e) = fs::write(&tmp, text.as_bytes()).and_then(|_| fs::rename(&tmp, &out_path)) {
        eprintln!("coverage_frontier_metamorphic: refused: {e}");
        return 2;
    }
    let proof = document.get_bool("proof_checks_pass").unwrap_or(false);
    println!("coverage_frontier_metamorphic: wrote {} development_identical={} protected_changed={} proof_checks_pass={}",
        out_path.display(),
        py_bool(document.get_bool("development_projection_identical").unwrap_or(false)),
        py_bool(document.get_bool("protected_aggregate_changed").unwrap_or(false)),
        py_bool(proof));
    if proof {
        0
    } else {
        1
    }
}
