//! Native ports of the sealed manifest, target and exposure-taxonomy tools
//! (T11.131.6):
//! * `research/sealed/population2/build_artifacts.py`
//! * `research/sealed/population3/make_exposure_taxonomy.py`
//! * `research/sealed/reserve3/build_targets.py`
//! * `research/sealed/reserve3/build_manifests.py`
//! * `research/sealed/reserve3/attempt2/build_manifests.py`
//! with the native query-extraction and sealed-manifest helpers they call.
//! **Not on the verdict path.**

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use crate::tools::csv;
use crate::tools::evidence_util as eu;
use crate::tools::measurement_util::PValue;
use crate::tools::sealed_common::*;
use crate::tools::sha256;

// ---------------------------------------------------------------------------
// extract_sealed_queries core
// ---------------------------------------------------------------------------

pub const ABSENT_REASON: &str =
    "not retrieved locally; requires the benchmark retrieval step, not the upstream .ml";
pub const PROBLEMS_ABSENT_REASON: &str =
    "no retrieved .bench/*/<task>/query.txt and no 'query' field in .bench/problems.json; the upstream .ml proof is not used";
pub const RULE: &str = "The query is never taken from the proof. A query is recorded only from an already-retrieved benchmark artefact under .bench/*/<task>/query.txt; the upstream .ml proof is not opened, parsed, or reconstructed from. When no retrieved query exists the status is 'absent'.";
pub const PROBLEMS_RULE: &str = "The query is never taken from the proof. A query is recorded from an already-retrieved benchmark artefact under .bench/*/<task>/query.txt when one exists. With --query-from-problems, and only when no retrieved artefact exists, it is taken verbatim from the 'query' field of the benchmark dataset .bench/problems.json (a benchmark artefact, not the human proof script) and recorded as source 'problems.json#query' with the SHA-256 of the exact bytes taken. The upstream .ml proof is only hashed, never opened, parsed, or reconstructed from. When neither source exists the status is 'absent'.";
pub const PROBLEMS_SOURCE: &str = "problems.json#query";

fn walk_query_files(dir: &Path, root: &Path, found: &mut BTreeMap<String, Vec<String>>) {
    let Ok(read) = fs::read_dir(dir) else { return };
    let mut entries: Vec<_> = read.flatten().collect();
    entries.sort_by_key(|entry| entry.file_name());
    let mut dirs = Vec::new();
    let mut files = Vec::new();
    for entry in entries {
        let path = entry.path();
        if entry.file_type().map(|t| t.is_dir()).unwrap_or(false) {
            if entry.file_name() == "s2n-bignum-bench" {
                continue;
            }
            dirs.push(path);
        } else if entry.file_type().map(|t| t.is_file()).unwrap_or(false) {
            if entry.file_name() == "query.txt" {
                files.push(path);
            }
        }
    }
    if !files.is_empty() {
        if let Some(task) = dir.file_name().and_then(|n| n.to_str()) {
            for file in files {
                if let Ok(rel) = rel_to(root, &file) {
                    found.entry(task.to_string()).or_default().push(rel);
                }
            }
        }
    }
    for sub in dirs {
        walk_query_files(&sub, root, found);
    }
}

fn retrieved_queries(root: &Path) -> BTreeMap<String, Vec<String>> {
    let mut found = BTreeMap::new();
    let bench = root.join(".bench");
    if bench.is_dir() {
        walk_query_files(&bench, root, &mut found);
    }
    for paths in found.values_mut() {
        paths.sort();
    }
    found
}

fn display_query_path(root: &Path, destination: &Path) -> String {
    let resolved = crate::tools::gov_util::realpath_py(destination);
    let root_resolved = crate::tools::gov_util::realpath_py(root);
    if let Ok(rel) = resolved.strip_prefix(&root_resolved) {
        rel.to_string_lossy().replace('\\', "/")
    } else {
        resolved.to_string_lossy().replace('\\', "/")
    }
}

fn problems_query(problems: &PValue, task: &str) -> Option<String> {
    let entry = problems.get(task)?;
    let text = entry.get("query")?.as_str()?;
    if text.trim().is_empty() {
        None
    } else {
        Some(text.to_string())
    }
}

pub fn extract_sealed_queries_impl(
    root: &Path,
    manifest_path: &Path,
    queries_dir: &Path,
    out_path: &Path,
    query_from_problems: bool,
) -> Result<(), String> {
    let manifest_text = fs::read_to_string(manifest_path)
        .map_err(|error| format!("cannot read {}: {error}", manifest_path.display()))?;
    let digest = sha256::hex(manifest_text.as_bytes());
    let prefix = digest[..8].to_string();
    let manifest_doc = crate::tools::json::parse_exact(manifest_text.as_bytes())
        .map_err(|error| format!("manifest is not valid JSON: {error}"))?;
    let targets = manifest_doc
        .get("targets")
        .and_then(crate::tools::json::Json::as_array)
        .ok_or_else(|| "manifest has no targets list".to_string())?;

    let available = retrieved_queries(root);
    let problems = if query_from_problems {
        let problems_path = root.join(".bench/problems.json");
        let bytes = fs::read(&problems_path)
            .map_err(|error| format!("cannot read {}: {error}", problems_path.display()))?;
        let doc = crate::tools::json::parse_exact(&bytes)?;
        let pv = PValue::from_json(&doc);
        if !matches!(pv, PValue::Obj(_)) {
            return Err(format!(
                "extract_sealed_queries: {} is not a JSON object",
                problems_path.display()
            ));
        }
        Some((pv, sha256::hex(&bytes)))
    } else {
        None
    };

    let mut sorted_targets: Vec<PValue> = targets.iter().map(|t| PValue::from_json(t)).collect();
    sorted_targets.sort_by(|a, b| {
        a.get_str("task")
            .unwrap_or("")
            .cmp(b.get_str("task").unwrap_or(""))
    });

    let mut entries: Vec<PValue> = Vec::new();
    let mut extracted = 0i64;
    let mut absent = 0i64;
    for target in &sorted_targets {
        let task = target.get_str("task").unwrap_or("").to_string();
        let arch = target.get_str("arch").unwrap_or("").to_string();
        let sources = available.get(&task).cloned().unwrap_or_default();
        if let Some(source) = sources.first() {
            let data = fs::read(root.join(source))
                .map_err(|error| format!("cannot read {source}: {error}"))?;
            let destination = queries_dir.join(format!("{task}.txt"));
            write_bytes(&destination, &data)?;
            entries.push(PValue::Obj(vec![
                ("task".into(), PValue::str(task)),
                ("arch".into(), PValue::str(arch)),
                ("status".into(), PValue::str("extracted")),
                ("source".into(), PValue::str(source.clone())),
                (
                    "query".into(),
                    PValue::str(display_query_path(root, &destination)),
                ),
                ("sha256".into(), PValue::str(sha256::hex(&data))),
                ("bytes".into(), PValue::int(data.len() as i64)),
                ("reason".into(), PValue::Null),
            ]));
            extracted += 1;
            continue;
        }
        let problem_text = problems
            .as_ref()
            .and_then(|(doc, _)| problems_query(doc, &task));
        if let Some(text) = problem_text {
            let data = text.as_bytes().to_vec();
            let destination = queries_dir.join(format!("{task}.txt"));
            write_bytes(&destination, &data)?;
            entries.push(PValue::Obj(vec![
                ("task".into(), PValue::str(task)),
                ("arch".into(), PValue::str(arch)),
                ("status".into(), PValue::str("extracted")),
                ("source".into(), PValue::str(PROBLEMS_SOURCE)),
                (
                    "query".into(),
                    PValue::str(display_query_path(root, &destination)),
                ),
                ("sha256".into(), PValue::str(sha256::hex(&data))),
                ("bytes".into(), PValue::int(data.len() as i64)),
                ("reason".into(), PValue::Null),
            ]));
            extracted += 1;
        } else {
            entries.push(PValue::Obj(vec![
                ("task".into(), PValue::str(task)),
                ("arch".into(), PValue::str(arch)),
                ("status".into(), PValue::str("absent")),
                ("source".into(), PValue::Null),
                ("query".into(), PValue::Null),
                ("sha256".into(), PValue::Null),
                ("bytes".into(), PValue::Null),
                (
                    "reason".into(),
                    PValue::str(if query_from_problems {
                        PROBLEMS_ABSENT_REASON
                    } else {
                        ABSENT_REASON
                    }),
                ),
            ]));
            absent += 1;
        }
    }
    let target_count = entries.len() as i64;
    let mut fields: Vec<(String, PValue)> = vec![
        ("schema".into(), PValue::str("sealed-query-separation/v1")),
        (
            "generated_by".into(),
            PValue::str("tools/extract_sealed_queries.py"),
        ),
        ("manifest_sha256".into(), PValue::str(digest)),
        ("manifest_sha256_prefix".into(), PValue::str(prefix)),
        (
            "rule".into(),
            PValue::str(if query_from_problems {
                PROBLEMS_RULE
            } else {
                RULE
            }),
        ),
        (
            "counts".into(),
            PValue::obj(vec![
                ("targets".into(), PValue::int(target_count)),
                ("extracted".into(), PValue::int(extracted)),
                ("absent".into(), PValue::int(absent)),
            ]),
        ),
        ("targets".into(), PValue::Arr(entries)),
    ];
    if let Some((_, problems_digest)) = problems {
        fields.push(("problems_sha256".into(), PValue::str(problems_digest)));
    }
    let document = PValue::Obj(fields);
    write_text(out_path, &json_indent2_sorted(&document))?;
    println!(
        "extract_sealed_queries: wrote {} (extracted={}, absent={}, targets={})",
        out_path.display(),
        extracted,
        absent,
        target_count
    );
    Ok(())
}

// ---------------------------------------------------------------------------
// make_sealed_manifest core
// ---------------------------------------------------------------------------

pub const PROTOCOL: &str = "tekmerion-sealed";
pub const MANIFEST_VERSION: i64 = 1;
pub const EXPECTED_STATUS: &str = "extracted";
pub const MANIFEST_STATUS: &str = "valid";

fn manifest_refuse(message: &str) -> Result<(), String> {
    Err(message.to_string())
}

pub fn make_sealed_manifest_impl(
    repo: &Path,
    targets_path: &Path,
    queries_path: &Path,
    out_path: &Path,
) -> Result<(), String> {
    let targets_doc = match read_json_pv(targets_path) {
        Ok(doc) => doc,
        Err(error) if error.contains("No such file") || error.contains("找不到") => {
            return manifest_refuse(&format!(
                "targets file not found: {}",
                targets_path.display()
            ))
        }
        Err(error) => {
            return manifest_refuse(&format!("targets file is not valid JSON: {error}"));
        }
    };
    let queries_doc = match read_json_pv(queries_path) {
        Ok(doc) => doc,
        Err(error) if error.contains("No such file") || error.contains("找不到") => {
            return manifest_refuse(&format!(
                "queries file not found: {}",
                queries_path.display()
            ))
        }
        Err(error) => {
            return manifest_refuse(&format!("queries file is not valid JSON: {error}"));
        }
    };
    let targets = targets_doc
        .get("targets")
        .and_then(PValue::as_arr)
        .filter(|items| !items.is_empty())
        .ok_or_else(|| "targets.json has no non-empty 'targets' list".to_string())?;
    let queries = queries_doc
        .get("targets")
        .and_then(PValue::as_arr)
        .filter(|items| !items.is_empty())
        .ok_or_else(|| "queries.json has no non-empty 'targets' list".to_string())?;
    if targets.len() != queries.len() {
        return manifest_refuse(&format!(
            "target/query count disagrees: targets={} queries={}",
            targets.len(),
            queries.len()
        ));
    }
    let counts = queries_doc
        .get("counts")
        .filter(|v| matches!(v, PValue::Obj(_)))
        .ok_or_else(|| "queries.json has no 'counts' object".to_string())?;
    if counts.get_i64("targets") != Some(targets.len() as i64) {
        return manifest_refuse(&format!(
            "queries.json counts.targets={:?} disagrees with target count {}",
            counts.get("targets"),
            targets.len()
        ));
    }
    if counts.get_i64("extracted") != Some(targets.len() as i64) {
        return manifest_refuse(&format!(
            "queries.json counts.extracted={:?} disagrees with target count {}",
            counts.get("extracted"),
            targets.len()
        ));
    }
    let mut by_task: BTreeMap<String, &PValue> = BTreeMap::new();
    for query in queries {
        let task = query
            .get_str("task")
            .filter(|t| !t.is_empty())
            .ok_or_else(|| format!("query entry without a task id: {query:?}"))?;
        if by_task.contains_key(task) {
            return manifest_refuse(&format!("duplicate query for task {task:?}"));
        }
        by_task.insert(task.to_string(), query);
    }
    let base = out_path.parent().unwrap_or_else(|| Path::new("."));
    let mut tasks_out: Vec<PValue> = Vec::new();
    let mut seen: BTreeSet<String> = BTreeSet::new();
    for (index, target) in targets.iter().enumerate() {
        let task = target
            .get_str("task")
            .filter(|t| !t.is_empty())
            .ok_or_else(|| format!("targets[{index}] has no task id"))?;
        if !seen.insert(task.to_string()) {
            return manifest_refuse(&format!("duplicate target task {task:?}"));
        }
        let arch = target.get_str("arch").unwrap_or("");
        if arch != "arm" && arch != "x86" {
            return manifest_refuse(&format!("target {task:?} has unsupported arch {arch:?}"));
        }
        let query = by_task
            .get(task)
            .ok_or_else(|| format!("no extracted query for target {task:?}"))?;
        if query.get_str("arch") != Some(arch) {
            return manifest_refuse(&format!(
                "target {task:?} arch {arch:?} disagrees with query arch {:?}",
                query.get_str("arch")
            ));
        }
        if query.get_str("status") != Some(EXPECTED_STATUS) {
            return manifest_refuse(&format!(
                "target {task:?} query status is {:?}, expected {:?}",
                query.get_str("status"),
                EXPECTED_STATUS
            ));
        }
        let source = query
            .get_str("source")
            .filter(|s| !s.is_empty())
            .ok_or_else(|| format!("target {task:?} query has no recorded source"))?;
        if source.to_ascii_lowercase().ends_with(".ml") {
            return manifest_refuse(&format!(
                "target {task:?} query source points at a .ml proof: {source:?}"
            ));
        }
        if source != PROBLEMS_SOURCE && !source.contains("query.txt") {
            return manifest_refuse(&format!(
                "target {task:?} query source {source:?} is neither a retrieved query.txt nor {PROBLEMS_SOURCE:?}"
            ));
        }
        let object_rel = target.get_str("object").unwrap_or("");
        let spec_rel = target.get_str("spec").unwrap_or("");
        let query_rel = query.get_str("query").unwrap_or("");
        let object_path = repo.join(object_rel);
        let spec_path = repo.join(spec_rel);
        let query_path = repo.join(query_rel);
        let checks: [(&str, &Path, Option<&str>); 3] = [
            ("object", &object_path, target.get_str("object_sha256")),
            ("spec", &spec_path, target.get_str("spec_sha256")),
            ("query", &query_path, query.get_str("sha256")),
        ];
        for (label, path, expected) in checks {
            let Some(expected) = expected.filter(|s| !s.is_empty()) else {
                return manifest_refuse(&format!("target {task:?} has no declared {label} digest"));
            };
            if !path.is_file() {
                return manifest_refuse(&format!(
                    "target {task:?} {label} is not a file: {}",
                    path.display()
                ));
            }
            let actual = sha256_file(path)?;
            if actual != expected.to_ascii_lowercase() {
                return manifest_refuse(&format!(
                    "target {task:?} {label} digest mismatch: declared={} actual={actual}",
                    expected.to_ascii_lowercase()
                ));
            }
        }
        tasks_out.push(PValue::Obj(vec![
            ("task".into(), PValue::str(task)),
            ("arch".into(), PValue::str(arch)),
            (
                "object_path".into(),
                PValue::str(relpath_string(&object_path, base)),
            ),
            (
                "object_sha256".into(),
                PValue::str(target.get_str("object_sha256").unwrap_or("")),
            ),
            (
                "statement_path".into(),
                PValue::str(relpath_string(&query_path, base)),
            ),
            (
                "statement_sha256".into(),
                PValue::str(query.get_str("sha256").unwrap_or("")),
            ),
            ("status".into(), PValue::str(MANIFEST_STATUS)),
            (
                "validation_proof_path".into(),
                PValue::str(relpath_string(&spec_path, base)),
            ),
            (
                "validation_proof_sha256".into(),
                PValue::str(target.get_str("spec_sha256").unwrap_or("")),
            ),
        ]));
    }
    if tasks_out.len() != targets.len() {
        return manifest_refuse(&format!(
            "emitted task count {} != target count {}",
            tasks_out.len(),
            targets.len()
        ));
    }
    let manifest = PValue::Obj(vec![
        ("protocol".into(), PValue::str(PROTOCOL)),
        ("version".into(), PValue::int(MANIFEST_VERSION)),
        ("synthetic".into(), PValue::Bool(false)),
        (
            "generated_by".into(),
            PValue::str("tools/make_sealed_manifest.py"),
        ),
        (
            "source_targets".into(),
            PValue::str(rel_to(repo, targets_path)?),
        ),
        (
            "source_queries".into(),
            PValue::str(rel_to(repo, queries_path)?),
        ),
        ("tasks".into(), PValue::Arr(tasks_out)),
    ]);
    let text = json_indent2_ordered(&manifest);
    write_text(out_path, &text)?;
    let digest = sha256::hex(text.as_bytes());
    println!(
        "wrote {} ({} tasks)",
        relpath_string(out_path, repo),
        manifest
            .get("tasks")
            .and_then(PValue::as_arr)
            .map(|items| items.len())
            .unwrap_or(0)
    );
    println!("manifest_sha256 {digest}");
    Ok(())
}

pub fn build_artifacts_run_cli(argv: &[String]) -> i32 {
    let root = root_abs();
    let mut here = root.join("research/sealed/population2");
    let mut action: Option<String> = None;
    let mut i = 0usize;
    while i < argv.len() {
        let token = argv[i].as_str();
        if token == "--dir" {
            if i + 1 >= argv.len() {
                eprintln!("build_artifacts: --dir needs a path");
                return 2;
            }
            here = crate::tools::gov_util::realpath_py(Path::new(&argv[i + 1]));
            i += 2;
            continue;
        }
        if action.is_some() {
            eprintln!(
                "build_artifacts: usage: build_artifacts.py [--dir DIR] extract|manifest|both"
            );
            return 2;
        }
        action = Some(token.to_string());
        i += 1;
    }
    let Some(action) = action else {
        eprintln!("build_artifacts: usage: build_artifacts.py [--dir DIR] extract|manifest|both");
        return 2;
    };
    if action != "extract" && action != "manifest" && action != "both" {
        eprintln!("build_artifacts: usage: build_artifacts.py [--dir DIR] extract|manifest|both");
        return 2;
    }
    if action == "extract" || action == "both" {
        let result = extract_sealed_queries_impl(
            &root,
            &here.join("targets.json"),
            &here.join("queries"),
            &here.join("queries.json"),
            true,
        );
        if let Err(message) = result {
            eprintln!("build_artifacts: {message}");
            return 1;
        }
    }
    if action == "manifest" || action == "both" {
        let result = make_sealed_manifest_impl(
            &root,
            &here.join("targets.json"),
            &here.join("queries.json"),
            &here.join("harness-manifest.json"),
        );
        if let Err(message) = result {
            eprintln!("make_sealed_manifest: REFUSE: {message}");
            return 2;
        }
    }
    0
}

// ---------------------------------------------------------------------------
// reserve3 build_targets.py
// ---------------------------------------------------------------------------

pub const RESERVE3_TASK: &str = "arm.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT";
pub const RESERVE3_OBJECT: &str = ".bench/s2n-bignum/arm/p384/bignum_tomont_p384.o";
pub const RESERVE3_OBJECT_REL_DIR: &str = "research/sealed/reserve3";

pub fn reserve3_build_targets_doc(root: &Path) -> Result<PValue, String> {
    let here = root.join(RESERVE3_OBJECT_REL_DIR);
    let obj = root.join(RESERVE3_OBJECT);
    if !obj.is_file() {
        return Err(format!(
            "reserve3: public object missing: {}",
            obj.display()
        ));
    }
    let object_sha = sha256_file(&obj)?;
    let problems = read_json_pv(&root.join(".bench/problems.json"))?;
    let entry = problems
        .get(RESERVE3_TASK)
        .filter(|v| matches!(v, PValue::Obj(_)))
        .ok_or_else(|| format!("reserve3: no public query for {RESERVE3_TASK}"))?;
    let query_text = entry
        .get_str("query")
        .ok_or_else(|| format!("reserve3: no public query for {RESERVE3_TASK}"))?;
    let query_bytes = query_text.as_bytes().to_vec();
    let query_sha = sha256::hex(&query_bytes);
    let contracts = read_json_pv(&root.join("research/axis-a/reserve-target-contracts-v4.json"))?;
    let rows = contracts
        .get("rows")
        .and_then(PValue::as_arr)
        .map(|rows| {
            rows.iter()
                .filter(|row| matches!(row, PValue::Obj(_)))
                .filter_map(|row| row.get_str("task").map(|t| (t.to_string(), row)))
                .collect::<BTreeMap<_, _>>()
        })
        .unwrap_or_default();
    let contract = rows
        .get(RESERVE3_TASK)
        .ok_or_else(|| "reserve3: public query digest disagrees with v4 contract".to_string())?;
    if contract.get_str("query_sha256") != Some(query_sha.as_str()) {
        return Err("reserve3: public query digest disagrees with v4 contract".to_string());
    }
    if contract
        .get("preconditions")
        .and_then(|v| v.get_i64("limb_count"))
        != Some(6)
    {
        return Err("reserve3: unexpected target limb count".to_string());
    }
    if contract
        .get("modulus_class")
        .and_then(|v| v.get_str("modulus_symbol"))
        != Some("p_384")
    {
        return Err("reserve3: target modulus is not the real public p_384".to_string());
    }
    let queries_dir = here.join("queries");
    write_bytes(
        &queries_dir.join(format!("{RESERVE3_TASK}.txt")),
        &query_bytes,
    )?;
    Ok(PValue::Obj(vec![
        (
            "schema".into(),
            PValue::str("tekmerion.reserve3-targets/v1"),
        ),
        (
            "generated_by".into(),
            PValue::str("research/sealed/reserve3/build_targets.py"),
        ),
        (
            "generated_for".into(),
            PValue::str("T11.117.15 (XCII.728) single-target cold protected spend"),
        ),
        ("population".into(), PValue::str("reserve3")),
        ("public_query_only".into(), PValue::Bool(true)),
        ("proof_accessed".into(), PValue::Bool(false)),
        (
            "selection".into(),
            PValue::obj(vec![
                (
                    "rule".into(),
                    PValue::str(
                        "Single preregistered reserve id selected by T11.117.15: the lexicographically first arm forward_montgomery_conversion id with a valid v4 matching private tomont witness in the v4 eligibility re-derivation; one target only.",
                    ),
                ),
                ("max_targets".into(), PValue::int(1)),
                ("ordering".into(), PValue::str("single selected id")),
            ]),
        ),
        (
            "targets".into(),
            PValue::Arr(vec![PValue::Obj(vec![
                ("task".into(), PValue::str(RESERVE3_TASK)),
                ("arch".into(), PValue::str("arm")),
                ("op".into(), PValue::str("tomont")),
                ("family".into(), PValue::str("p384")),
                (
                    "query_shape_class".into(),
                    PValue::str("forward_montgomery_conversion"),
                ),
                ("object".into(), PValue::str(RESERVE3_OBJECT)),
                ("object_sha256".into(), PValue::str(object_sha)),
                (
                    "query".into(),
                    PValue::str(format!("research/sealed/reserve3/queries/{RESERVE3_TASK}.txt")),
                ),
                ("query_sha256".into(), PValue::str(query_sha)),
                (
                    "query_bytes".into(),
                    PValue::int(query_bytes.len() as i64),
                ),
                (
                    "query_source".into(),
                    PValue::str("problems.json#query"),
                ),
                ("modulus_symbol".into(), PValue::str("p_384")),
                ("real_public_modulus".into(), PValue::Bool(true)),
                ("like_modulus".into(), PValue::Bool(false)),
                ("proof_accessed".into(), PValue::Bool(false)),
            ])]),
        ),
    ]))
}

pub fn reserve3_build_targets_run_cli(argv: &[String]) -> i32 {
    let root = root_abs();
    let mut write = false;
    for arg in argv {
        match arg.as_str() {
            "--write" => write = true,
            "-h" | "--help" => {
                println!("usage: build_targets [--write]");
                return 0;
            }
            other => {
                eprintln!("build_targets: error: unrecognized arguments: {other}");
                return 2;
            }
        }
    }
    let doc = match reserve3_build_targets_doc(&root) {
        Ok(doc) => doc,
        Err(message) => {
            eprintln!("{message}");
            return 1;
        }
    };
    let text = json_indent2_sorted(&doc);
    let here = root.join(RESERVE3_OBJECT_REL_DIR);
    if write {
        let destination = here.join("targets.json");
        if let Err(error) = write_text(&destination, &text) {
            eprintln!("build_targets: {error}");
            return 1;
        }
        println!(
            "wrote {}",
            rel_to(&root, &destination).unwrap_or_else(|_| destination.display().to_string())
        );
    }
    println!("targets_sha256 {}", sha256::hex(text.as_bytes()));
    0
}

// ---------------------------------------------------------------------------
// reserve3 build_manifests.py
// ---------------------------------------------------------------------------

pub fn reserve3_build_manifests_docs(
    root: &Path,
    freeze_commit: &str,
) -> Result<(PValue, PValue, PValue), String> {
    let here = root.join("research/sealed/reserve3");
    let targets_doc = read_json_pv(&here.join("targets.json"))?;
    let queries_doc = read_json_pv(&here.join("queries.json"))?;
    let targets = targets_doc
        .get("targets")
        .and_then(PValue::as_arr)
        .ok_or_else(|| "reserve3: targets.json has no targets".to_string())?;
    let queries_map: BTreeMap<String, &PValue> = queries_doc
        .get("targets")
        .and_then(PValue::as_arr)
        .map(|rows| {
            rows.iter()
                .filter_map(|row| row.get_str("task").map(|t| (t.to_string(), row)))
                .collect()
        })
        .unwrap_or_default();
    let mut tasks: Vec<PValue> = Vec::new();
    for target in targets {
        let task = target.get_str("task").unwrap_or("").to_string();
        let objective = root.join(target.get_str("object").unwrap_or(""));
        let statement = root.join(target.get_str("query").unwrap_or(""));
        let query = queries_map
            .get(&task)
            .ok_or_else(|| format!("reserve3: missing query for {task}"))?;
        if !objective.is_file() || !statement.is_file() {
            return Err(format!("reserve3: missing public input for {task}"));
        }
        let object_sha = sha256_file(&objective)?;
        let statement_sha = sha256_file(&statement)?;
        if object_sha != target.get_str("object_sha256").unwrap_or("") {
            return Err(format!("reserve3: object digest mismatch for {task}"));
        }
        if statement_sha != target.get_str("query_sha256").unwrap_or("")
            || statement_sha != query.get_str("sha256").unwrap_or("")
        {
            return Err(format!("reserve3: query digest mismatch for {task}"));
        }
        tasks.push(PValue::Obj(vec![
            ("task".into(), PValue::str(task.clone())),
            (
                "arch".into(),
                PValue::str(target.get_str("arch").unwrap_or("")),
            ),
            (
                "object_path".into(),
                PValue::str(format!(
                    "../../../{}",
                    target.get_str("object").unwrap_or("")
                )),
            ),
            ("object_sha256".into(), PValue::str(object_sha)),
            (
                "statement_path".into(),
                PValue::str(format!("queries/{task}.txt")),
            ),
            ("statement_sha256".into(), PValue::str(statement_sha)),
            ("status".into(), PValue::str("valid")),
            (
                "query_source".into(),
                PValue::str(query.get_str("source").unwrap_or("")),
            ),
            ("proof_accessed".into(), PValue::Bool(false)),
        ]));
    }
    let base = PValue::Obj(vec![
        ("protocol".into(), PValue::str("tekmerion-sealed")),
        ("version".into(), PValue::int(1)),
        ("synthetic".into(), PValue::Bool(false)),
        (
            "generated_by".into(),
            PValue::str("research/sealed/reserve3/build_manifests.py"),
        ),
        (
            "source_targets".into(),
            PValue::str("research/sealed/reserve3/targets.json"),
        ),
        (
            "source_queries".into(),
            PValue::str("research/sealed/reserve3/queries.json"),
        ),
        ("public_query_object_only".into(), PValue::Bool(true)),
        ("validation_proof_omitted".into(), PValue::Bool(true)),
        ("tasks".into(), PValue::Arr(tasks)),
    ]);
    let sealed_ids = base
        .get("tasks")
        .and_then(PValue::as_arr)
        .map(|rows| {
            PValue::Arr(
                rows.iter()
                    .filter_map(|row| row.get_str("task").map(|t| PValue::str(t)))
                    .collect(),
            )
        })
        .unwrap_or(PValue::Arr(Vec::new()));
    let guard = PValue::Obj(vec![
        ("freeze_commit".into(), PValue::str(freeze_commit)),
        ("freeze_tag".into(), PValue::str(freeze_commit)),
        ("sealed_ids".into(), sealed_ids),
        (
            "note".into(),
            PValue::str(
                "T11.117.15 / XCII.728 single-target reserve3 spend: immutable commit SHA freeze identity, one arm forward-Montgomery p384 target, public query/object only; no proof path is stored, read or hashed.",
            ),
        ),
    ]);
    let mut jail_fields = match base.clone() {
        PValue::Obj(fields) => fields,
        _ => Vec::new(),
    };
    jail_fields.push((
        "sealed_guard".into(),
        PValue::obj(vec![
            ("manifest".into(), PValue::str("guard-manifest.json")),
            ("freeze_tag".into(), PValue::str(freeze_commit)),
            (
                "freeze_attestation".into(),
                PValue::str("freeze-attestation.json"),
            ),
        ]),
    ));
    let jail = PValue::Obj(jail_fields);
    Ok((base, jail, guard))
}

pub fn reserve3_build_manifests_run_cli(argv: &[String]) -> i32 {
    let root = root_abs();
    let mut freeze_commit: Option<String> = None;
    let mut write = false;
    let mut i = 0usize;
    while i < argv.len() {
        let arg = argv[i].as_str();
        if arg == "--freeze-commit" {
            if i + 1 >= argv.len() {
                eprintln!(
                    "build_manifests: error: argument --freeze-commit: expected one argument"
                );
                return 2;
            }
            freeze_commit = Some(argv[i + 1].clone());
            i += 2;
        } else if let Some(value) = arg.strip_prefix("--freeze-commit=") {
            freeze_commit = Some(value.to_string());
            i += 1;
        } else if arg == "--write" {
            write = true;
            i += 1;
        } else if arg == "-h" || arg == "--help" {
            println!("usage: build_manifests --freeze-commit SHA [--write]");
            return 0;
        } else {
            eprintln!("build_manifests: error: unrecognized arguments: {arg}");
            return 2;
        }
    }
    let Some(freeze_commit) = freeze_commit else {
        eprintln!("build_manifests: error: the following arguments are required: --freeze-commit");
        return 2;
    };
    let (base, jail, guard) = match reserve3_build_manifests_docs(&root, &freeze_commit) {
        Ok(docs) => docs,
        Err(message) => {
            eprintln!("{message}");
            return 1;
        }
    };
    let here = root.join("research/sealed/reserve3");
    for (name, doc) in [
        ("harness-manifest.json", base),
        ("harness-manifest-jail.json", jail),
        ("guard-manifest.json", guard),
    ] {
        let text = json_indent2_sorted(&doc);
        if write {
            if let Err(error) = write_text(&here.join(name), &text) {
                eprintln!("build_manifests: {error}");
                return 1;
            }
            println!("wrote research/sealed/reserve3/{name}");
        }
        println!("{name}_sha256 {}", sha256::hex(text.as_bytes()));
    }
    0
}

// ---------------------------------------------------------------------------
// attempt2 build_manifests.py
// ---------------------------------------------------------------------------

pub const ATTEMPT2_TASK: &str = RESERVE3_TASK;
pub const ATTEMPT2_OBJECT: &str = RESERVE3_OBJECT;
pub const ATTEMPT2_QUERY: &str =
    "research/sealed/reserve3/attempt2/queries/arm.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT.txt";

pub fn attempt2_build_manifests_docs(
    root: &Path,
    freeze_commit: &str,
) -> Result<(PValue, PValue, PValue, PValue), String> {
    if freeze_commit.len() != 40
        || !freeze_commit
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
    {
        return Err(format!(
            "reserve3 attempt2: freeze commit is not a 40-hex sha: {}",
            crate::tools::gov_util::py_repr(freeze_commit)
        ));
    }
    let here = root.join("research/sealed/reserve3/attempt2");
    let obj = root.join(ATTEMPT2_OBJECT);
    let statement = root.join(ATTEMPT2_QUERY);
    if !obj.is_file() || !statement.is_file() {
        return Err("reserve3 attempt2: missing public object or query".to_string());
    }
    let object_sha = sha256_file(&obj)?;
    let statement_bytes =
        fs::read(&statement).map_err(|error| format!("reserve3 attempt2: {error}"))?;
    let statement_sha = sha256::hex(&statement_bytes);
    let contracts = read_json_pv(&root.join("research/axis-a/reserve-target-contracts-v4.json"))?;
    let contract = contracts
        .get("rows")
        .and_then(PValue::as_arr)
        .and_then(|rows| {
            rows.iter()
                .find(|row| row.get_str("task") == Some(ATTEMPT2_TASK))
        })
        .ok_or_else(|| "reserve3 attempt2: target absent from v4 contracts".to_string())?;
    if contract.get_str("query_sha256") != Some(statement_sha.as_str()) {
        return Err(
            "reserve3 attempt2: public query digest disagrees with v4 contract".to_string(),
        );
    }
    if let Some(expected_object) = contract.get("object_sha256") {
        if !matches!(expected_object, PValue::Null)
            && expected_object.as_str() != Some(object_sha.as_str())
        {
            return Err("reserve3 attempt2: object digest disagrees with v4 contract".to_string());
        }
    }
    if contract
        .get("preconditions")
        .and_then(|v| v.get_i64("limb_count"))
        != Some(6)
    {
        return Err("reserve3 attempt2: unexpected target limb count".to_string());
    }
    if contract
        .get("modulus_class")
        .and_then(|v| v.get_str("modulus_symbol"))
        != Some("p_384")
    {
        return Err("reserve3 attempt2: target modulus is not the real public p_384".to_string());
    }
    let object_path = relpath_string(&obj, &here);
    let targets = PValue::Obj(vec![
        (
            "schema".into(),
            PValue::str("tekmerion.reserve3-attempt2-targets/v1"),
        ),
        (
            "generated_by".into(),
            PValue::str("research/sealed/reserve3/attempt2/build_manifests.py"),
        ),
        (
            "generated_for".into(),
            PValue::str(
                "T11.118.5 (XCII.750) second attempt; first refused at routing before the kernel",
            ),
        ),
        ("population".into(), PValue::str("reserve3")),
        ("attempt_number".into(), PValue::int(2)),
        ("public_query_only".into(), PValue::Bool(true)),
        ("proof_accessed".into(), PValue::Bool(false)),
        (
            "selection".into(),
            PValue::obj(vec![
                (
                    "rule".into(),
                    PValue::str(
                        "Single same target returned to the active reserve by the append-only void of attempt 1 (T11.118.5); one target only, no re-selection.",
                    ),
                ),
                ("max_targets".into(), PValue::int(1)),
                ("ordering".into(), PValue::str("single selected id")),
            ]),
        ),
        (
            "targets".into(),
            PValue::Arr(vec![PValue::Obj(vec![
                ("task".into(), PValue::str(ATTEMPT2_TASK)),
                ("arch".into(), PValue::str("arm")),
                ("op".into(), PValue::str("tomont")),
                ("family".into(), PValue::str("p384")),
                (
                    "query_shape_class".into(),
                    contract
                        .get("query_shape_class")
                        .cloned()
                        .unwrap_or(PValue::Null),
                ),
                ("object".into(), PValue::str(ATTEMPT2_OBJECT)),
                ("object_sha256".into(), PValue::str(object_sha.clone())),
                ("query".into(), PValue::str(ATTEMPT2_QUERY)),
                ("query_sha256".into(), PValue::str(statement_sha.clone())),
                (
                    "query_bytes".into(),
                    PValue::int(statement_bytes.len() as i64),
                ),
                ("query_source".into(), PValue::str("problems.json#query")),
                ("modulus_symbol".into(), PValue::str("p_384")),
                ("real_public_modulus".into(), PValue::Bool(true)),
                ("like_modulus".into(), PValue::Bool(false)),
                ("proof_accessed".into(), PValue::Bool(false)),
            ])]),
        ),
    ]);
    let tasks = PValue::Arr(vec![PValue::Obj(vec![
        ("task".into(), PValue::str(ATTEMPT2_TASK)),
        ("arch".into(), PValue::str("arm")),
        ("object_path".into(), PValue::str(object_path)),
        ("object_sha256".into(), PValue::str(object_sha)),
        (
            "statement_path".into(),
            PValue::str(format!("queries/{ATTEMPT2_TASK}.txt")),
        ),
        ("statement_sha256".into(), PValue::str(statement_sha)),
        ("status".into(), PValue::str("valid")),
        ("query_source".into(), PValue::str("problems.json#query")),
        ("proof_accessed".into(), PValue::Bool(false)),
    ])]);
    let base = PValue::Obj(vec![
        ("protocol".into(), PValue::str("tekmerion-sealed")),
        ("version".into(), PValue::int(1)),
        ("synthetic".into(), PValue::Bool(false)),
        (
            "generated_by".into(),
            PValue::str("research/sealed/reserve3/attempt2/build_manifests.py"),
        ),
        (
            "source_targets".into(),
            PValue::str("research/sealed/reserve3/attempt2/targets.json"),
        ),
        (
            "source_queries".into(),
            PValue::str("research/sealed/reserve3/queries.json"),
        ),
        ("public_query_object_only".into(), PValue::Bool(true)),
        ("validation_proof_omitted".into(), PValue::Bool(true)),
        ("tasks".into(), tasks),
    ]);
    let guard = PValue::Obj(vec![
        ("freeze_commit".into(), PValue::str(freeze_commit)),
        ("freeze_tag".into(), PValue::str(freeze_commit)),
        (
            "sealed_ids".into(),
            PValue::Arr(vec![PValue::str(ATTEMPT2_TASK)]),
        ),
        (
            "note".into(),
            PValue::str(
                "T11.118.5 / XCII.750 reserve3 attempt 2: second attempt; first refused at routing before the kernel. Immutable commit SHA freeze identity, one arm forward-Montgomery p384 target, public query/object only; no proof path is stored, read or hashed.",
            ),
        ),
    ]);
    let mut jail_fields = match base.clone() {
        PValue::Obj(fields) => fields,
        _ => Vec::new(),
    };
    jail_fields.push((
        "sealed_guard".into(),
        PValue::obj(vec![
            ("manifest".into(), PValue::str("guard-manifest.json")),
            ("freeze_tag".into(), PValue::str(freeze_commit)),
            (
                "freeze_attestation".into(),
                PValue::str("freeze-attestation.json"),
            ),
        ]),
    ));
    let jail = PValue::Obj(jail_fields);
    Ok((targets, base, jail, guard))
}

pub fn attempt2_build_manifests_run_cli(argv: &[String]) -> i32 {
    let root = root_abs();
    let mut freeze_commit: Option<String> = None;
    let mut write = false;
    let mut i = 0usize;
    while i < argv.len() {
        let arg = argv[i].as_str();
        if arg == "--freeze-commit" {
            if i + 1 >= argv.len() {
                eprintln!(
                    "build_manifests: error: argument --freeze-commit: expected one argument"
                );
                return 2;
            }
            freeze_commit = Some(argv[i + 1].clone());
            i += 2;
        } else if let Some(value) = arg.strip_prefix("--freeze-commit=") {
            freeze_commit = Some(value.to_string());
            i += 1;
        } else if arg == "--write" {
            write = true;
            i += 1;
        } else if arg == "-h" || arg == "--help" {
            println!("usage: build_manifests --freeze-commit SHA [--write]");
            return 0;
        } else {
            eprintln!("build_manifests: error: unrecognized arguments: {arg}");
            return 2;
        }
    }
    let Some(freeze_commit) = freeze_commit else {
        eprintln!("build_manifests: error: the following arguments are required: --freeze-commit");
        return 2;
    };
    let (targets, base, jail, guard) = match attempt2_build_manifests_docs(&root, &freeze_commit) {
        Ok(docs) => docs,
        Err(message) => {
            eprintln!("{message}");
            return 1;
        }
    };
    let here = root.join("research/sealed/reserve3/attempt2");
    for (name, doc) in [
        ("targets.json", targets),
        ("harness-manifest.json", base),
        ("harness-manifest-jail.json", jail),
        ("guard-manifest.json", guard),
    ] {
        let text = json_indent2_sorted(&doc);
        if write {
            if let Err(error) = write_text(&here.join(name), &text) {
                eprintln!("build_manifests: {error}");
                return 1;
            }
            println!("wrote research/sealed/reserve3/attempt2/{name}");
        }
        println!("{name}_sha256 {}", sha256::hex(text.as_bytes()));
    }
    0
}

// ---------------------------------------------------------------------------
// population3 make_exposure_taxonomy.py
// ---------------------------------------------------------------------------

fn py_dict_counts_display(counts: &BTreeMap<String, i64>) -> String {
    let parts: Vec<String> = counts
        .iter()
        .map(|(key, value)| format!("{}: {value}", crate::tools::gov_util::py_repr(key)))
        .collect();
    format!("{{{}}}", parts.join(", "))
}

pub fn make_exposure_taxonomy_run_cli(argv: &[String]) -> i32 {
    for arg in argv {
        match arg.as_str() {
            "-h" | "--help" => {
                println!("usage: make_exposure_taxonomy");
                return 0;
            }
            other => {
                eprintln!("make_exposure_taxonomy: error: unrecognized arguments: {other}");
                return 2;
            }
        }
    }
    let root = root_abs();
    let result: Result<(), String> = (|| {
        let ledger = read_json_pv(&root.join("research/axis-a/construction-exposure.json"))?;
        let ledger_by_task: BTreeMap<String, &PValue> = ledger
            .get("targets")
            .and_then(PValue::as_arr)
            .map(|items| {
                items
                    .iter()
                    .filter_map(|e| e.get_str("task").map(|t| (t.to_string(), e)))
                    .collect()
            })
            .unwrap_or_default();
        let pop2 = read_json_pv(&root.join("research/sealed/population2/harness-manifest.json"))?;
        let census_tasks: Vec<String> = pop2
            .get("tasks")
            .and_then(PValue::as_arr)
            .map(|items| {
                items
                    .iter()
                    .filter_map(|t| t.get_str("task").map(|s| s.to_string()))
                    .collect()
            })
            .unwrap_or_default();
        let selected = read_json_pv(&root.join("research/sealed/population3/targets.json"))?;
        let selected_targets: Vec<&PValue> = selected
            .get("targets")
            .and_then(PValue::as_arr)
            .map(|items| items.iter().collect())
            .unwrap_or_default();
        let selected_tasks: Vec<String> = selected_targets
            .iter()
            .filter_map(|t| t.get_str("task").map(|s| s.to_string()))
            .collect();
        let coverage_text = read_text(&root.join("research/sealed/coverage-at-freeze.csv"))?;
        let coverage_rows = csv::parse_dicts(&coverage_text)?;
        let coverage: BTreeMap<String, BTreeMap<String, String>> = coverage_rows
            .into_iter()
            .filter_map(|row| row.get("task").cloned().map(|t| (t, row)))
            .collect();
        let x546_source = "research/receipts/xcii546-postcondition-shapes.md";
        let census_only_basis = "XCII.546 records a typed refusal at close for this target with answer_bytes=0 (no answer emitted); the query came from problems.json#query; no receipt states its hand proof was opened or its kernel output used to change the constructor.";
        let mut sealed: Vec<PValue> = Vec::new();
        for task in &census_tasks {
            let row = coverage.get(task);
            let get = |key: &str| -> PValue {
                row.and_then(|r| r.get(key))
                    .map(|v| PValue::str(v.clone()))
                    .unwrap_or(PValue::Null)
            };
            if let Some(entry) = ledger_by_task.get(task) {
                let evidence = entry
                    .get("evidence")
                    .and_then(PValue::as_arr)
                    .map(|items| items.iter().collect::<Vec<_>>())
                    .unwrap_or_default();
                let basis: Vec<PValue> = evidence
                    .iter()
                    .map(|e| e.get("reading").cloned().unwrap_or(PValue::Null))
                    .collect();
                let sections: Vec<PValue> = evidence
                    .iter()
                    .map(|e| e.get("section").cloned().unwrap_or(PValue::Null))
                    .collect();
                sealed.push(PValue::Obj(vec![
                    ("task".into(), PValue::str(task.clone())),
                    (
                        "arch".into(),
                        PValue::str(entry.get_str("arch").unwrap_or("")),
                    ),
                    ("op".into(), get("op")),
                    ("family".into(), get("family")),
                    ("status".into(), get("status")),
                    (
                        "exposure_class".into(),
                        entry.get("exposure_class").cloned().unwrap_or(PValue::Null),
                    ),
                    (
                        "human_proof_consulted".into(),
                        entry
                            .get("human_proof_consulted")
                            .cloned()
                            .unwrap_or(PValue::Null),
                    ),
                    (
                        "kernel_checked_by_constructor".into(),
                        entry
                            .get("kernel_checked_by_constructor")
                            .cloned()
                            .unwrap_or(PValue::Null),
                    ),
                    (
                        "source".into(),
                        PValue::str("research/axis-a/construction-exposure.json"),
                    ),
                    ("basis".into(), PValue::Arr(basis)),
                    ("evidence_section".into(), PValue::Arr(sections)),
                ]));
            } else {
                sealed.push(PValue::Obj(vec![
                    ("task".into(), PValue::str(task.clone())),
                    ("arch".into(), get("arch")),
                    ("op".into(), get("op")),
                    ("family".into(), get("family")),
                    ("status".into(), get("status")),
                    ("exposure_class".into(), PValue::str("census-only")),
                    (
                        "human_proof_consulted".into(),
                        PValue::str("no-evidence-of-consultation"),
                    ),
                    ("kernel_checked_by_constructor".into(), PValue::Bool(false)),
                    ("source".into(), PValue::str(x546_source)),
                    (
                        "basis".into(),
                        PValue::Arr(vec![PValue::str(census_only_basis)]),
                    ),
                ]));
            }
        }
        let mut selected_entries: Vec<PValue> = Vec::new();
        for task in &selected_tasks {
            let target = selected_targets
                .iter()
                .find(|t| t.get_str("task") == Some(task.as_str()))
                .ok_or_else(|| format!("selected target missing: {task}"))?;
            let row = coverage.get(task);
            let op = target.get_str("op").unwrap_or("");
            let mut extra: Vec<PValue> = Vec::new();
            if op == "demont" {
                extra.push(PValue::str("XCII.552 §2 enumerates the ARM fixed-modulus ranges the constructor was calibrated against (p256, p256k1, p521, sm2) and omits p384; the full task id appears in no receipt."));
            }
            if op == "inv" {
                extra.push(PValue::str("XCII.546 types the modular-inverse family as modular_conditional_inverse and returns a typed refusal (`needs modular inverse witness`); the full task id appears in no receipt."));
            }
            if op == "montinv" {
                extra.push(PValue::str("XCII.546 types the Montgomery-inverse family as montgomery_conditional_inverse and returns a typed refusal (`needs Montgomery inverse recurrence`); the full task id appears in no receipt."));
            }
            let ledger_entry = ledger_by_task.get(task);
            let (source, exposure_class, human_proof_consulted, kernel_checked, basis) =
                if let Some(entry) = ledger_entry {
                    let evidence = entry
                        .get("evidence")
                        .and_then(PValue::as_arr)
                        .map(|items| items.iter().collect::<Vec<_>>())
                        .unwrap_or_default();
                    (
                        PValue::str("research/axis-a/construction-exposure.json"),
                        entry.get("exposure_class").cloned().unwrap_or(PValue::Null),
                        entry
                            .get("human_proof_consulted")
                            .cloned()
                            .unwrap_or(PValue::Null),
                        entry
                            .get("kernel_checked_by_constructor")
                            .cloned()
                            .unwrap_or(PValue::Null),
                        evidence
                            .iter()
                            .map(|e| e.get("reading").cloned().unwrap_or(PValue::Null))
                            .collect::<Vec<_>>(),
                    )
                } else {
                    let mut basis_vec: Vec<PValue> = vec![PValue::str(
                        "Selected only because its full task id appears in no file under research/receipts/ and it is an `unsupported` Axis A row; there is no constructor output for its shape, so its kernel output was never used.",
                    )];
                    basis_vec.append(&mut extra);
                    (
                        PValue::str("research/sealed/coverage-at-freeze.csv"),
                        PValue::str("census-only"),
                        PValue::str("no-evidence-of-consultation"),
                        PValue::Bool(false),
                        basis_vec,
                    )
                };
            let mut item = PValue::Obj(vec![
                ("task".into(), PValue::str(task.clone())),
                (
                    "arch".into(),
                    PValue::str(target.get_str("arch").unwrap_or("")),
                ),
                ("op".into(), PValue::str(op)),
                (
                    "family".into(),
                    PValue::str(target.get_str("family").unwrap_or("")),
                ),
                (
                    "status".into(),
                    row.and_then(|r| r.get("status"))
                        .map(|v| PValue::str(v.clone()))
                        .unwrap_or(PValue::Null),
                ),
                ("exposure_class".into(), exposure_class),
                ("human_proof_consulted".into(), human_proof_consulted),
                ("kernel_checked_by_constructor".into(), kernel_checked),
                ("source".into(), source),
                ("basis".into(), PValue::Arr(basis)),
            ]);
            if let Some(entry) = ledger_entry {
                if let Some(emissions) = entry.get("diagnosis_emissions") {
                    if !matches!(emissions, PValue::Null) {
                        if let PValue::Obj(ref mut fields) = item {
                            fields.push(("diagnosis_emissions".into(), emissions.clone()));
                        }
                    }
                }
            }
            selected_entries.push(item);
        }
        let count_classes = |entries: &[PValue]| -> BTreeMap<String, i64> {
            let mut counts = BTreeMap::new();
            for entry in entries {
                if let Some(class) = entry.get_str("exposure_class") {
                    *counts.entry(class.to_string()).or_insert(0) += 1;
                }
            }
            counts
        };
        let counts35 = count_classes(&sealed);
        let counts_sel = count_classes(&selected_entries);
        let consulted_or_exposed = selected_entries
            .iter()
            .filter(|entry| {
                matches!(
                    entry.get_str("exposure_class"),
                    Some("consulted") | Some("development-exposed")
                )
            })
            .count() as i64;
        let document = PValue::Obj(vec![
            (
                "schema".into(),
                PValue::str("tekmerion.exposure-taxonomy.v1"),
            ),
            (
                "generated_by".into(),
                PValue::str("research/sealed/population3/make_exposure_taxonomy.py"),
            ),
            ("generated_for".into(), PValue::str("xcii580")),
            (
                "supersedes_generated_for".into(),
                PValue::str("xcii575"),
            ),
            (
                "question".into(),
                PValue::str(
                    "For each sealed target and each population-3 candidate, what do the records establish about human-proof consultation and constructor development? A target is selectable only if it is neither consulted nor development-exposed.",
                ),
            ),
            (
                "classes".into(),
                PValue::obj(vec![
                    (
                        "consulted",
                        PValue::str("the human proof was opened/read at any point"),
                    ),
                    (
                        "development-exposed",
                        PValue::str(
                            "the constructor was iterated against this target's own kernel output, its emitted ranges were compared with its hand proof, or the target was emitted while diagnosing the harness",
                        ),
                    ),
                    (
                        "census-only",
                        PValue::str(
                            "appears only as a typed refusal/emission in a census receipt; its own kernel output was never used to change the constructor, and no human proof was opened",
                        ),
                    ),
                    (
                        "clean-object",
                        PValue::str(
                            "a synthetic/mutated object with no human proof and no development iteration",
                        ),
                    ),
                    (
                        "unknown",
                        PValue::str(
                            "the records do not decide census-only vs development-exposed; never treated as clean or selectable",
                        ),
                    ),
                ]),
            ),
            (
                "sources".into(),
                PValue::Arr(vec![
                    PValue::str("research/axis-a/construction-exposure.json"),
                    PValue::str("research/sealed/population2/harness-manifest.json"),
                    PValue::str("research/sealed/coverage-at-freeze.csv"),
                    PValue::str(x546_source),
                    PValue::str("research/sealed/population3/targets.json"),
                ]),
            ),
            (
                "policy".into(),
                PValue::str(
                    "Harness diagnosis uses exposed targets only: emitting a target while diagnosing the harness makes it development-exposed for any later sealed run, regardless of the kernel outcome.",
                ),
            ),
            (
                "summary".into(),
                PValue::obj(vec![
                    (
                        "sealed_targets_total",
                        PValue::int(sealed.len() as i64),
                    ),
                    (
                        "sealed_targets_by_class",
                        PValue::Obj(
                            counts35
                                .iter()
                                .map(|(k, v)| (k.clone(), PValue::int(*v)))
                                .collect(),
                        ),
                    ),
                    (
                        "selected_population_total",
                        PValue::int(selected_entries.len() as i64),
                    ),
                    (
                        "selected_population_by_class",
                        PValue::Obj(
                            counts_sel
                                .iter()
                                .map(|(k, v)| (k.clone(), PValue::int(*v)))
                                .collect(),
                        ),
                    ),
                    (
                        "consulted_or_development_exposed_selected",
                        PValue::int(consulted_or_exposed),
                    ),
                ]),
            ),
            ("sealed_targets".into(), PValue::Arr(sealed)),
            ("selected_population".into(), PValue::Arr(selected_entries)),
            (
                "ruling".into(),
                PValue::str(
                    "No target named in construction-exposure.json is clean. The four ARM fixed-modulus demont census targets and arm.bignum_demont_p384 are development-exposed; arm.bignum_demont_p384 was emitted repeatedly during harness diagnosis before the population-3 run and is therefore development-exposed regardless of the kernel outcome (its kernel run did not close). The four x86 demont census targets are unknown. The remaining 27 population-2 census targets appear only as typed refusals in XCII.546 and are census-only. The population-3 selection was drawn from the census-only class, but one selected target (arm.bignum_demont_p384) became development-exposed during diagnosis, so the recorded run is not an evaluation of a clean target.",
                ),
            ),
        ]);
        let out = root.join("research/sealed/population3/exposure-taxonomy.json");
        write_text(&out, &json_indent2_sorted(&document))?;
        println!("wrote {}", out.display());
        println!("sealed classes: {}", py_dict_counts_display(&counts35));
        println!("selected classes: {}", py_dict_counts_display(&counts_sel));
        Ok(())
    })();
    match result {
        Ok(()) => 0,
        Err(message) => {
            eprintln!("{message}");
            1
        }
    }
}
