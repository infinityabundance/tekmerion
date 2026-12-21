//! `library_trust_guard` — default-deny helper-library trust guard for capture
//! paths (T11.131.5 port of `tools/library_trust_guard.py`).
//! **Not on the verdict path.**

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use crate::tools::csv;
use crate::tools::gov_util;
use crate::tools::json::{self, Json};

pub const MARKER_TOKEN: &str = "TEKMERION_PRELOADED_IMAGE_MARKER_V1";
pub const MARKER_FILE_NAME: &str = "TEKMERION_PRELOADED_IMAGE_MARKER";
pub const MANIFEST_SCAN_LIMIT_BYTES: u64 = 4 * 1024 * 1024;

fn realpath_string(path: &Path) -> String {
    gov_util::realpath_string(path)
}

fn is_within(path: &Path, root: &Path) -> bool {
    gov_util::real_is_within(path, root)
}

fn contains_subslice(haystack: &[u8], needle: &[u8]) -> bool {
    if needle.is_empty() || haystack.len() < needle.len() {
        return false;
    }
    haystack
        .windows(needle.len())
        .any(|window| window == needle)
}

fn marker_findings_in_file(path: &Path, findings: &mut Vec<String>, seen: &mut BTreeSet<String>) {
    let Ok(meta) = fs::metadata(path) else {
        return;
    };
    if meta.len() > MANIFEST_SCAN_LIMIT_BYTES {
        return;
    }
    let Ok(data) = fs::read(path) else {
        return;
    };
    if contains_subslice(&data, MARKER_TOKEN.as_bytes()) {
        let item = format!("marker-token:{}", path.display());
        if seen.insert(item.clone()) {
            findings.push(item);
        }
    }
    if path.extension().and_then(|e| e.to_str()) == Some("ml")
        && contains_subslice(&data, b"Marshal.from_string")
    {
        let item = format!("marshal-from-string:{}", path.display());
        if seen.insert(item.clone()) {
            findings.push(item);
        }
    }
}

pub fn detect_preloaded(library_dir: &Path, extra_modules: &[String]) -> Vec<String> {
    let mut findings = Vec::new();
    let mut seen = BTreeSet::new();
    if !library_dir.is_dir() {
        return findings;
    }
    let Ok(read) = fs::read_dir(library_dir) else {
        return findings;
    };
    let mut entries: Vec<PathBuf> = read.filter_map(|e| e.ok()).map(|e| e.path()).collect();
    entries.sort_by(|a, b| a.to_string_lossy().cmp(&b.to_string_lossy()));
    for entry in entries {
        if !entry.is_file() {
            continue;
        }
        let name = entry
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("")
            .to_string();
        if name == MARKER_FILE_NAME
            || name.contains("PRELOADED_IMAGE_MARKER")
            || name.ends_with(".preloaded-image.marker")
        {
            let item = format!("marker-file:{}", entry.display());
            if seen.insert(item.clone()) {
                findings.push(item);
            }
            continue;
        }
        let suffix = entry.extension().and_then(|e| e.to_str()).unwrap_or("");
        if matches!(suffix, "ml" | "cmx" | "cmi" | "marker" | "txt") {
            marker_findings_in_file(&entry, &mut findings, &mut seen);
        }
    }
    for module in extra_modules {
        for ext in [".ml", ".cmx", ".cmi"] {
            let path = library_dir.join(format!("{module}{ext}"));
            if path.is_file() {
                marker_findings_in_file(&path, &mut findings, &mut seen);
            }
        }
    }
    findings
}

fn collect_task_ids(value: &Json, ids: &mut BTreeSet<String>) {
    match value {
        Json::Obj(map) => {
            if let Some(Json::Str(task)) = map.get("task") {
                if !task.is_empty() {
                    ids.insert(task.clone());
                }
            }
            for child in map.values() {
                collect_task_ids(child, ids);
            }
        }
        Json::Arr(items) => {
            for child in items {
                collect_task_ids(child, ids);
            }
        }
        _ => {}
    }
}

pub fn load_benchmark_reserve_ids(repo_root: &Path) -> Option<BTreeSet<String>> {
    let mut ids = BTreeSet::new();
    let coverage = repo_root.join("research/axis-a/coverage.csv");
    if coverage.is_file() {
        let text = fs::read_to_string(&coverage).ok()?;
        let rows = csv::parse(&text).ok()?;
        if let Some((header, body)) = rows.split_first() {
            let task_index = header.iter().position(|col| col == "task");
            if let Some(index) = task_index {
                for row in body {
                    if let Some(task) = row.get(index) {
                        let task = gov_util::strip_py(task);
                        if !task.is_empty() {
                            ids.insert(task.to_string());
                        }
                    }
                }
            }
        }
    }
    let json_paths = [
        "research/sealed/targets.json",
        "research/sealed/harness-manifest.json",
        "research/sealed/population2/harness-manifest.json",
        "research/sealed/population3/harness-manifest.json",
        "research/sealed/reserve-populations.json",
        "research/sealed/reserve-populations-v2.json",
        "research/sealed/reserve-populations-v3.json",
    ];
    for rel in json_paths {
        let path = repo_root.join(rel);
        if !path.is_file() {
            continue;
        }
        let text = fs::read_to_string(&path).ok()?;
        let data = json::parse(text.as_bytes()).ok()?;
        collect_task_ids(&data, &mut ids);
    }
    Some(ids)
}

pub struct GuardArgs {
    pub task: String,
    pub arch: String,
    pub library_dir: PathBuf,
    pub object: String,
    pub statement: String,
    pub manifest: String,
    pub extra_modules: Vec<String>,
    pub allow_preloaded_image_dev_corpus: bool,
    pub repo_root: PathBuf,
}

pub fn validate_dev_scope(args: &GuardArgs, repo_root: &Path) -> Option<String> {
    let dev_root = repo_root.join("research/dev-corpus");
    let object = Path::new(&args.object);
    if !is_within(object, &dev_root) {
        return Some(format!(
            "object-outside-dev-corpus:{}",
            realpath_string(object)
        ));
    }
    let statement = Path::new(&args.statement);
    if !is_within(statement, &dev_root) {
        return Some(format!(
            "statement-outside-dev-corpus:{}",
            realpath_string(statement)
        ));
    }
    if args.manifest.is_empty() {
        return Some("dev-corpus-manifest-missing".to_string());
    }
    let manifest = Path::new(&args.manifest);
    if !is_within(manifest, &dev_root) {
        return Some(format!(
            "manifest-outside-dev-corpus:{}",
            realpath_string(manifest)
        ));
    }
    if !manifest.is_file() {
        return Some(format!(
            "dev-corpus-manifest-unreadable:{}",
            manifest.display()
        ));
    }
    let Some(blocked) = load_benchmark_reserve_ids(repo_root) else {
        return Some("benchmark-reserve-ids-unverifiable".to_string());
    };
    if blocked.contains(&args.task) {
        return Some(format!("task-is-benchmark-or-reserve-id:{}", args.task));
    }
    let Ok(text) = fs::read_to_string(manifest) else {
        return Some(format!(
            "dev-corpus-manifest-unreadable:{}",
            manifest.display()
        ));
    };
    let Ok(data) = json::parse(text.as_bytes()) else {
        return Some(format!(
            "dev-corpus-manifest-unreadable:{}",
            manifest.display()
        ));
    };
    let tasks = data
        .as_obj()
        .and_then(|obj| obj.get("tasks"))
        .and_then(Json::as_array);
    let Some(tasks) = tasks else {
        return Some(format!(
            "dev-corpus-manifest-has-no-tasks:{}",
            manifest.display()
        ));
    };
    let entry = tasks.iter().find(|item| {
        item.as_obj()
            .and_then(|obj| obj.get("task"))
            .and_then(Json::as_str)
            == Some(args.task.as_str())
    });
    let Some(entry) = entry else {
        return Some(format!("task-not-in-dev-corpus-manifest:{}", args.task));
    };
    let base = manifest
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    for (field, supplied) in [
        ("object_path", &args.object),
        ("statement_path", &args.statement),
    ] {
        let mut value = entry.get(field);
        if field == "statement_path" && is_falsy(value) {
            value = entry.get("query");
        }
        let Some(Json::Str(value_text)) = value else {
            return Some(format!("dev-manifest-entry-missing-{field}:{}", args.task));
        };
        if value_text.is_empty() {
            return Some(format!("dev-manifest-entry-missing-{field}:{}", args.task));
        }
        let resolved_path = Path::new(value_text);
        let resolved = if resolved_path.is_absolute() {
            resolved_path.to_path_buf()
        } else {
            base.join(resolved_path)
        };
        if !is_within(&resolved, &dev_root) {
            return Some(format!(
                "manifest-{field}-outside-dev-corpus:{}",
                realpath_string(&resolved)
            ));
        }
        if gov_util::realpath_py(&resolved) != gov_util::realpath_py(Path::new(supplied)) {
            return Some(format!("{field}-does-not-match-dev-manifest:{}", args.task));
        }
    }
    None
}

fn is_falsy(value: Option<&Json>) -> bool {
    match value {
        None | Some(Json::Null) => true,
        Some(Json::Bool(false)) => true,
        Some(Json::Str(text)) => text.is_empty(),
        Some(Json::Int(number)) => *number == 0,
        Some(Json::UInt(number)) => *number == 0,
        Some(Json::Num(number)) => *number == 0.0,
        Some(Json::Arr(items)) => items.is_empty(),
        Some(Json::Obj(map)) => map.is_empty(),
        _ => false,
    }
}

fn default_repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn parse_cli(args: &[String]) -> Result<GuardArgs, i32> {
    let mut task = None;
    let mut arch = None;
    let mut library_dir = None;
    let mut object = None;
    let mut statement = None;
    let mut manifest = String::new();
    let mut extra_modules = Vec::new();
    let mut allow = false;
    let mut repo_root = default_repo_root();
    let mut i = 0usize;
    while i < args.len() {
        let arg = args[i].as_str();
        let mut take_value = |name: &str| -> Result<String, i32> {
            if i + 1 >= args.len() {
                eprintln!("library_trust_guard: error: argument {name}: expected one argument");
                return Err(2);
            }
            let value = args[i + 1].clone();
            i += 2;
            Ok(value)
        };
        match arg {
            "--task" => task = Some(take_value("--task")?),
            "--arch" => arch = Some(take_value("--arch")?),
            "--library-dir" => library_dir = Some(PathBuf::from(take_value("--library-dir")?)),
            "--object" => object = Some(take_value("--object")?),
            "--statement" => statement = Some(take_value("--statement")?),
            "--manifest" => manifest = take_value("--manifest")?,
            "--extra-module" => extra_modules.push(take_value("--extra-module")?),
            "--allow-preloaded-image-dev-corpus" => {
                allow = true;
                i += 1;
            }
            "--repo-root" => repo_root = PathBuf::from(take_value("--repo-root")?),
            "-h" | "--help" => {
                println!("usage: library_trust_guard --task TASK --arch ARCH --library-dir DIR --object PATH --statement PATH [--manifest PATH] [--extra-module NAME] [--allow-preloaded-image-dev-corpus]");
                return Err(0);
            }
            other => {
                eprintln!("library_trust_guard: error: unrecognized arguments: {other}");
                return Err(2);
            }
        }
    }
    let (Some(task), Some(arch), Some(library_dir), Some(object), Some(statement)) =
        (task, arch, library_dir, object, statement)
    else {
        eprintln!("library_trust_guard: error: --task, --arch, --library-dir, --object and --statement are required");
        return Err(2);
    };
    Ok(GuardArgs {
        task,
        arch,
        library_dir,
        object,
        statement,
        manifest,
        extra_modules,
        allow_preloaded_image_dev_corpus: allow,
        repo_root,
    })
}

pub fn evaluate_guard(args: &GuardArgs) -> (i32, String, String) {
    let library = args.library_dir.as_path();
    let findings = detect_preloaded(library, &args.extra_modules);
    if findings.is_empty() {
        return (
            0,
            format!(
                "library_trust_guard: task={} verdict=allow reason=no-preloaded-image-marker library={}\n",
                args.task,
                realpath_string(library)
            ),
            String::new(),
        );
    }
    if !args.allow_preloaded_image_dev_corpus {
        let mut err = format!(
            "library_trust_guard: task={} verdict=refuse reason=preloaded-image-forbidden library={}\n",
            args.task,
            realpath_string(library)
        );
        for finding in &findings {
            err.push_str(&format!("library_trust_guard: preloaded-evidence={finding}\n"));
        }
        err.push_str("sealed: refused: preloaded-image helper library/module detected; marshaled theorem values bypass kernel replay and are forbidden for sealed/admitted/official-evaluator/reserve captures. Use a kernel-replayed helper library; --allow-preloaded-image-dev-corpus is development-corpus only.\n");
        return (3, String::new(), err);
    }
    if let Some(reason) = validate_dev_scope(args, &args.repo_root) {
        let err = format!(
            "library_trust_guard: task={} verdict=refuse reason=dev-opt-in-rejected detail={reason} library={}\nsealed: refused: --allow-preloaded-image-dev-corpus rejected ({reason}); the opt-in requires task/object/statement/manifest under research/dev-corpus/ and not a benchmark or reserve id.\n",
            args.task,
            realpath_string(library)
        );
        return (3, String::new(), err);
    }
    let mut out = format!(
        "library_trust_guard: task={} verdict=allow reason=preloaded-image-dev-corpus-opt-in library={} object={} statement={} manifest={}\n",
        args.task,
        realpath_string(library),
        realpath_string(Path::new(&args.object)),
        realpath_string(Path::new(&args.statement)),
        realpath_string(Path::new(&args.manifest))
    );
    for finding in &findings {
        out.push_str(&format!("library_trust_guard: preloaded-evidence={finding}\n"));
    }
    (0, out, String::new())
}

pub fn run_cli(args: &[String]) -> i32 {
    let parsed = match parse_cli(args) {
        Ok(values) => values,
        Err(code) => return code,
    };
    let (code, out, err) = evaluate_guard(&parsed);
    if !out.is_empty() {
        print!("{out}");
    }
    if !err.is_empty() {
        eprint!("{err}");
    }
    code
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn fixture(name: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!(
            "tekmerion-guard-{name}-{}-{nanos}",
            std::process::id()
        ));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn detects_marker_token_marker_file_and_marshal_loader() {
        let dir = fixture("detect");
        fs::write(dir.join("a.ml"), format!("(* {MARKER_TOKEN} *)")).unwrap();
        fs::write(dir.join(MARKER_FILE_NAME), b"x").unwrap();
        fs::write(dir.join("loader.ml"), "let x = Marshal.from_string s 0").unwrap();
        let findings = detect_preloaded(&dir, &["extra".into()]);
        assert!(findings.iter().any(|f| f.starts_with("marker-file:")));
        assert!(findings.iter().any(|f| f.starts_with("marker-token:")));
        assert!(findings
            .iter()
            .any(|f| f.starts_with("marshal-from-string:")));
        fs::write(dir.join("extra.cmx"), MARKER_TOKEN).unwrap();
        let findings = detect_preloaded(&dir, &["extra".into()]);
        assert!(findings
            .iter()
            .any(|f| f.starts_with("marker-token:") && f.ends_with("extra.cmx")));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn clean_library_is_allowed() {
        let dir = fixture("clean");
        fs::write(dir.join("a.ml"), "let x = 1").unwrap();
        assert!(detect_preloaded(&dir, &[]).is_empty());
        let _ = fs::remove_dir_all(&dir);
    }
}
