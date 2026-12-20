//! Native port of `tools/extract_sealed_queries.py` (T11.131.6b).
//! **Not on the verdict path.**

use std::fs;
use std::path::{Path, PathBuf};

use crate::tools::measurement_util::PValue;
use crate::tools::sealed_common::*;
use crate::tools::sha256;

pub const ABSENT_REASON: &str =
    "not retrieved locally; requires the benchmark retrieval step, not the upstream .ml";
pub const PROBLEMS_ABSENT_REASON: &str = "no retrieved .bench/*/<task>/query.txt and no 'query' field in .bench/problems.json; the upstream .ml proof is not used";
pub const RULE: &str = "The query is never taken from the proof. A query is recorded only from an already-retrieved benchmark artefact under .bench/*/<task>/query.txt; the upstream .ml proof is not opened, parsed, or reconstructed from. When no retrieved query exists the status is 'absent'.";
pub const PROBLEMS_RULE: &str = "The query is never taken from the proof. A query is recorded from an already-retrieved benchmark artefact under .bench/*/<task>/query.txt when one exists. With --query-from-problems, and only when no retrieved artefact exists, it is taken verbatim from the 'query' field of the benchmark dataset .bench/problems.json (a benchmark artefact, not the human proof script) and recorded as source 'problems.json#query' with the SHA-256 of the exact bytes taken. The upstream .ml proof is only hashed, never opened, parsed, or reconstructed from. When neither source exists the status is 'absent'.";
pub const PROBLEMS_SOURCE: &str = "problems.json#query";

fn manifest_digest(root: &Path) -> Result<(String, String), String> {
    let manifest = root.join("research/sealed/targets.json");
    let text = read_text(&manifest)?;
    let digest = sha256::hex(text.as_bytes());
    let prefix = digest[..digest.len().min(8)].to_string();
    Ok((digest, prefix))
}

fn load_targets(root: &Path) -> Result<Vec<PValue>, String> {
    let manifest = root.join("research/sealed/targets.json");
    let doc = read_json_pv(&manifest)?;
    let items = doc
        .get("targets")
        .and_then(PValue::as_arr)
        .ok_or_else(|| "targets.json has no targets".to_string())?;
    Ok(items.to_vec())
}

fn collect_retrieved_queries(
    bench: &Path,
    root: &Path,
) -> Result<Vec<(String, Vec<String>)>, String> {
    let mut map: std::collections::BTreeMap<String, Vec<String>> =
        std::collections::BTreeMap::new();
    if !bench.is_dir() {
        return Ok(Vec::new());
    }
    fn go(dir: &Path, root: &Path, map: &mut std::collections::BTreeMap<String, Vec<String>>) {
        let Ok(read) = fs::read_dir(dir) else { return };
        let mut entries: Vec<PathBuf> = read.flatten().map(|e| e.path()).collect();
        entries.sort();
        let mut has_query = false;
        for path in &entries {
            if path.is_dir() {
                if path
                    .file_name()
                    .map(|n| n == "s2n-bignum-bench")
                    .unwrap_or(false)
                {
                    continue;
                }
                go(path, root, map);
            } else if path.file_name().map(|n| n == "query.txt").unwrap_or(false) {
                has_query = true;
            }
        }
        if has_query {
            let task = dir
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            let rel = rel_to_string(root, &dir.join("query.txt"));
            map.entry(task).or_default().push(rel);
        }
    }
    go(bench, root, &mut map);
    let mut out: Vec<(String, Vec<String>)> = map.into_iter().collect();
    for (_, paths) in &mut out {
        paths.sort();
    }
    Ok(out)
}

fn load_problems(root: &Path) -> Result<PValue, String> {
    let path = root.join(".bench/problems.json");
    let document = read_json_pv(&path)?;
    if !matches!(document, PValue::Obj(_)) {
        return Err(format!(
            "extract_sealed_queries: {} is not a JSON object",
            path.display()
        ));
    }
    Ok(document)
}

fn display_query_path(destination: &Path, root: &Path) -> String {
    let resolved = crate::tools::gov_util::realpath_py(destination);
    let root_real = crate::tools::gov_util::realpath_py(root);
    match resolved.strip_prefix(&root_real) {
        Ok(rel) => rel.to_string_lossy().replace('\\', "/"),
        Err(_) => resolved.to_string_lossy().replace('\\', "/"),
    }
}

fn problems_query<'a>(problems: &'a PValue, task: &str) -> Option<&'a str> {
    let entry = problems.get(task)?;
    if !matches!(entry, PValue::Obj(_)) {
        return None;
    }
    let text = entry.get("query")?.as_str()?;
    if text.trim().is_empty() {
        return None;
    }
    Some(text)
}

pub fn run_cli(argv: &[String]) -> i32 {
    let root = root_abs();
    let mut out = root.join("research/sealed/queries.json");
    let mut queries_dir = root.join("research/sealed/queries");
    let mut query_from_problems = false;
    let mut i = 0usize;
    while i < argv.len() {
        match argv[i].as_str() {
            "--out" => {
                i += 1;
                if i >= argv.len() {
                    eprintln!("extract_sealed_queries: error: --out requires a value");
                    return 2;
                }
                out = PathBuf::from(&argv[i]);
            }
            "--queries-dir" => {
                i += 1;
                if i >= argv.len() {
                    eprintln!("extract_sealed_queries: error: --queries-dir requires a value");
                    return 2;
                }
                queries_dir = PathBuf::from(&argv[i]);
            }
            "--query-from-problems" => query_from_problems = true,
            "-h" | "--help" => {
                println!("usage: extract_sealed_queries [-h] [--out OUT] [--queries-dir DIR] [--query-from-problems]");
                return 0;
            }
            other => {
                eprintln!("extract_sealed_queries: error: unrecognized arguments: {other}");
                return 2;
            }
        }
        i += 1;
    }
    match run(&root, &out, &queries_dir, query_from_problems) {
        Ok(()) => 0,
        Err(error) => {
            eprintln!("extract_sealed_queries: {error}");
            1
        }
    }
}

fn run(
    root: &Path,
    out: &Path,
    queries_dir: &Path,
    query_from_problems: bool,
) -> Result<(), String> {
    let (digest, prefix) = manifest_digest(root)?;
    let available = collect_retrieved_queries(&root.join(".bench"), root)?;
    let problems = if query_from_problems {
        Some(load_problems(root)?)
    } else {
        None
    };
    let problems_digest = if query_from_problems {
        Some(sha256_file(&root.join(".bench/problems.json"))?)
    } else {
        None
    };
    let mut targets = load_targets(root)?;
    targets.sort_by(|a, b| {
        a.get_str("task")
            .unwrap_or("")
            .cmp(b.get_str("task").unwrap_or(""))
    });
    let mut entries: Vec<PValue> = Vec::new();
    let mut extracted = 0i64;
    let mut absent = 0i64;
    for target in &targets {
        let task = target
            .get_str("task")
            .ok_or_else(|| "target without task".to_string())?
            .to_string();
        let arch = target.get_str("arch").unwrap_or("").to_string();
        let sources: Vec<String> = available
            .iter()
            .find(|(t, _)| t == &task)
            .map(|(_, paths)| paths.clone())
            .unwrap_or_default();
        if let Some(source) = sources.first() {
            let data = read_bytes(&root.join(source))?;
            fs::create_dir_all(queries_dir)
                .map_err(|e| format!("cannot create {}: {e}", queries_dir.display()))?;
            let destination = queries_dir.join(format!("{task}.txt"));
            write_bytes(&destination, &data)?;
            let query_display = display_query_path(&destination, root);
            entries.push(PValue::obj(vec![
                ("task", PValue::str(task)),
                ("arch", PValue::str(arch)),
                ("status", PValue::str("extracted")),
                ("source", PValue::str(source.clone())),
                ("query", PValue::str(query_display)),
                ("sha256", PValue::str(sha256::hex(&data))),
                ("bytes", PValue::int(data.len() as i64)),
                ("reason", PValue::Null),
            ]));
            extracted += 1;
            continue;
        }
        let problem_text = problems
            .as_ref()
            .and_then(|doc| problems_query(doc, &task))
            .map(|s| s.to_string());
        if let Some(problem_text) = problem_text {
            let data = problem_text.into_bytes();
            fs::create_dir_all(queries_dir)
                .map_err(|e| format!("cannot create {}: {e}", queries_dir.display()))?;
            let destination = queries_dir.join(format!("{task}.txt"));
            write_bytes(&destination, &data)?;
            let query_display = display_query_path(&destination, root);
            entries.push(PValue::obj(vec![
                ("task", PValue::str(task)),
                ("arch", PValue::str(arch)),
                ("status", PValue::str("extracted")),
                ("source", PValue::str(PROBLEMS_SOURCE)),
                ("query", PValue::str(query_display)),
                ("sha256", PValue::str(sha256::hex(&data))),
                ("bytes", PValue::int(data.len() as i64)),
                ("reason", PValue::Null),
            ]));
            extracted += 1;
        } else {
            entries.push(PValue::obj(vec![
                ("task", PValue::str(task)),
                ("arch", PValue::str(arch)),
                ("status", PValue::str("absent")),
                ("source", PValue::Null),
                ("query", PValue::Null),
                ("sha256", PValue::Null),
                ("bytes", PValue::Null),
                (
                    "reason",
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
    let count = entries.len() as i64;
    let mut document = PValue::obj(vec![
        ("schema", PValue::str("sealed-query-separation/v1")),
        (
            "generated_by",
            PValue::str("tools/extract_sealed_queries.py"),
        ),
        ("manifest_sha256", PValue::str(digest)),
        ("manifest_sha256_prefix", PValue::str(prefix)),
        (
            "rule",
            PValue::str(if query_from_problems {
                PROBLEMS_RULE
            } else {
                RULE
            }),
        ),
        (
            "counts",
            PValue::obj(vec![
                ("targets", PValue::int(count)),
                ("extracted", PValue::int(extracted)),
                ("absent", PValue::int(absent)),
            ]),
        ),
        ("targets", PValue::Arr(entries)),
    ]);
    if let Some(digest) = problems_digest {
        document.set("problems_sha256", PValue::str(digest));
    }
    write_text(out, &json_indent2_sorted(&document))?;
    println!(
        "extract_sealed_queries: wrote {} (extracted={}, absent={}, targets={})",
        out.display(),
        extracted,
        absent,
        count
    );
    Ok(())
}
