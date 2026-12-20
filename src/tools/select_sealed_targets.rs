//! Native port of `tools/select_sealed_targets.py` (T11.131.6b).
//! **Not on the verdict path.**

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use crate::tools::csv;
use crate::tools::measurement_regex::Regex;
use crate::tools::measurement_util::PValue;
use crate::tools::sealed_common::*;
use crate::tools::sha256;

pub const FREEZE_NUMBER: u64 = 218;
pub const SELECTION_RECEIPT: &str = "research/receipts/xcii218-sealed-targets.md";
pub const N_PER_ARCH: usize = 6;
pub const MIN_DISTINCT_OPS: usize = 6;

#[derive(Debug, Clone)]
pub struct Receipt {
    pub path: String,
    pub alnum: BTreeSet<String>,
    pub ident: BTreeSet<String>,
    pub name_alnum: BTreeSet<String>,
    pub name_ident: BTreeSet<String>,
    pub task_refs: BTreeSet<String>,
}

#[derive(Debug, Clone)]
pub struct Candidate {
    pub task: String,
    pub arch: String,
    pub op: String,
    pub family: String,
    pub object: PathBuf,
    pub spec: Option<PathBuf>,
    pub canonical: bool,
}

#[derive(Default)]
struct Group {
    arm: Vec<Candidate>,
    x86: Vec<Candidate>,
}

fn sha256_spec(path: &Path, digests: &BTreeMap<String, String>) -> Result<String, String> {
    if let Ok(digest) = sha256::hex_file(path) {
        return Ok(digest);
    }
    let root = root_abs();
    let key = rel_to_string(&root, path);
    if let Some(digest) = digests.get(&key) {
        return Ok(digest.clone());
    }
    Err(format!("cannot hash spec: {}", path.display()))
}

fn display_path(root: &Path, path: &Path) -> String {
    let real = crate::tools::gov_util::realpath_py(path);
    let root_real = crate::tools::gov_util::realpath_py(root);
    match real.strip_prefix(&root_real) {
        Ok(rel) => rel.to_string_lossy().replace('\\', "/"),
        Err(_) => path.to_string_lossy().replace('\\', "/"),
    }
}

fn rel_or_none(root: &Path, path: Option<&Path>) -> Option<String> {
    path.map(|p| {
        let real = crate::tools::gov_util::realpath_py(p);
        let root_real = crate::tools::gov_util::realpath_py(root);
        match real.strip_prefix(&root_real) {
            Ok(rel) => rel.to_string_lossy().replace('\\', "/"),
            Err(_) => p.to_string_lossy().replace('\\', "/"),
        }
    })
}

pub fn load_rows_from(path: &Path) -> Result<Vec<BTreeMap<String, String>>, String> {
    let text = read_text(path)?;
    csv::parse_dicts(&text)
}

fn load_proof_spec_digests(root: &Path) -> BTreeMap<String, String> {
    let path = root.join("research/sealed/proof-spec-digests.json");
    let mut out = BTreeMap::new();
    if !path.is_file() {
        return out;
    }
    let Ok(doc) = read_json_pv(&path) else {
        return out;
    };
    let Some(members) = doc.as_obj() else {
        return out;
    };
    for (key, value) in members {
        let Some(text) = value.as_str() else { continue };
        let normalized = text.trim().to_lowercase();
        if normalized.len() == 64
            && normalized
                .chars()
                .all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase())
        {
            out.insert(key.clone(), normalized);
        }
    }
    out
}

fn collect_files_sorted(root: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    fn go(dir: &Path, out: &mut Vec<PathBuf>) {
        let Ok(read) = fs::read_dir(dir) else { return };
        for entry in read.flatten() {
            let path = entry.path();
            let Ok(kind) = entry.file_type() else {
                continue;
            };
            if kind.is_dir() {
                go(&path, out);
            } else if kind.is_file() {
                out.push(path);
            }
        }
    }
    if root.is_dir() {
        go(root, &mut out);
    }
    out.sort_by(|a, b| {
        a.to_string_lossy()
            .replace('\\', "/")
            .cmp(&b.to_string_lossy().replace('\\', "/"))
    });
    out
}

fn receipt_is_excluded(root: &Path, path: &Path, apply_cutoff: bool) -> bool {
    let sealed = crate::tools::gov_util::realpath_py(&root.join("research/sealed"));
    let resolved = crate::tools::gov_util::realpath_py(path);
    if resolved.starts_with(&sealed) {
        return true;
    }
    let rel = {
        let root_real = crate::tools::gov_util::realpath_py(root);
        resolved
            .strip_prefix(&root_real)
            .ok()
            .map(|r| r.to_string_lossy().replace('\\', "/"))
    };
    if rel.as_deref() == Some(SELECTION_RECEIPT) {
        return true;
    }
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    if let Ok(re) = Regex::new(r"^xcii\d+-sealed-population.*\.md$") {
        if re.is_match(&name) {
            return true;
        }
    }
    if apply_cutoff {
        if let Ok(re) = Regex::new(r"^xcii(\d+)-") {
            if let Some(m) = re.find(&name) {
                if let Some(n) = m.group(&name, 1).and_then(|s| s.parse::<u64>().ok()) {
                    if n >= FREEZE_NUMBER {
                        return true;
                    }
                }
            }
        }
    }
    false
}

pub fn load_receipts(root: &Path, receipts_root: &Path, apply_cutoff: bool) -> Vec<Receipt> {
    let alnum_re = Regex::new(r"[A-Za-z0-9]+").unwrap();
    let ident_re = Regex::new(r"[A-Za-z0-9_]+").unwrap();
    let task_re = Regex::new(r"(?:arm|x86)\.[A-Za-z0-9_]+\.[A-Za-z0-9_]+").unwrap();
    let mut receipts = Vec::new();
    for path in collect_files_sorted(receipts_root) {
        if receipt_is_excluded(root, &path, apply_cutoff) {
            continue;
        }
        let Ok(bytes) = fs::read(&path) else { continue };
        let text = String::from_utf8_lossy(&bytes).into_owned();
        let lower = text.to_lowercase();
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        let name_lower = name.to_lowercase();
        let mut alnum = BTreeSet::new();
        for m in alnum_re.find_iter(&lower) {
            alnum.insert(lower[m.start..m.end].to_string());
        }
        let mut ident = BTreeSet::new();
        for m in ident_re.find_iter(&lower) {
            ident.insert(lower[m.start..m.end].to_string());
        }
        let mut name_alnum = BTreeSet::new();
        for m in alnum_re.find_iter(&name_lower) {
            name_alnum.insert(name_lower[m.start..m.end].to_string());
        }
        let mut name_ident = BTreeSet::new();
        for m in ident_re.find_iter(&name_lower) {
            name_ident.insert(name_lower[m.start..m.end].to_string());
        }
        let mut task_refs = BTreeSet::new();
        for m in task_re.find_iter(&text) {
            task_refs.insert(text[m.start..m.end].to_string());
        }
        receipts.push(Receipt {
            path: display_path(root, &path),
            alnum,
            ident,
            name_alnum,
            name_ident,
            task_refs,
        });
    }
    receipts
}

pub fn derive_touched(rows: &[BTreeMap<String, String>], receipts: &[Receipt]) -> BTreeSet<String> {
    let mut content_ident: BTreeSet<String> = BTreeSet::new();
    let mut name_ident: BTreeSet<String> = BTreeSet::new();
    let mut referenced_tasks: BTreeSet<String> = BTreeSet::new();
    for receipt in receipts {
        content_ident.extend(receipt.ident.iter().cloned());
        name_ident.extend(receipt.name_ident.iter().cloned());
        referenced_tasks.extend(receipt.task_refs.iter().cloned());
    }
    let mut touched: BTreeSet<String> = BTreeSet::new();
    let mut base_to_ops: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for row in rows {
        let op = row.get("op").cloned().unwrap_or_default();
        let solver = row.get("solver").cloned().unwrap_or_default();
        let provenance = row.get("provenance").cloned().unwrap_or_default();
        let construction = row.get("construction").cloned().unwrap_or_default();
        if !solver.is_empty() || !provenance.is_empty() || !construction.is_empty() {
            touched.insert(op.clone());
        }
        let task = row.get("task").cloned().unwrap_or_default();
        if referenced_tasks.contains(&task) {
            touched.insert(op.clone());
        }
        let base = task.split('.').nth(1).unwrap_or("").to_string();
        base_to_ops.entry(base).or_default().insert(op);
    }
    for (base, ops) in &base_to_ops {
        if content_ident.contains(&base.to_lowercase()) {
            for op in ops {
                touched.insert(op.clone());
            }
        }
    }
    let all_ops: BTreeSet<String> = rows
        .iter()
        .filter_map(|row| row.get("op").cloned())
        .collect();
    for op in all_ops {
        if name_ident.contains(&op.to_lowercase()) {
            touched.insert(op);
        }
    }
    touched
}

pub fn receipt_mentions(op: &str, receipts: &[Receipt]) -> usize {
    let needle = op.to_lowercase();
    receipts
        .iter()
        .filter(|r| r.alnum.contains(&needle) || r.name_alnum.contains(&needle))
        .count()
}

pub fn is_canonical(row: &BTreeMap<String, String>) -> bool {
    let task = row.get("task").cloned().unwrap_or_default();
    let suffix = task.split('.').nth(2).unwrap_or("");
    !(suffix.starts_with("LOCAL_") || suffix.contains("_UNOPT_"))
}

pub fn resolve_object(root: &Path, arch: &str, base: &str) -> Option<PathBuf> {
    let object_root = root.join(".bench/s2n-bignum");
    let target_name = format!("{base}.o");
    let mut hits: Vec<PathBuf> = Vec::new();
    fn go(dir: &Path, name: &str, out: &mut Vec<PathBuf>) {
        let Ok(read) = fs::read_dir(dir) else { return };
        for entry in read.flatten() {
            let path = entry.path();
            let Ok(kind) = entry.file_type() else {
                continue;
            };
            if kind.is_dir() {
                go(&path, name, out);
            } else if kind.is_file() && path.file_name().map(|n| n == name).unwrap_or(false) {
                out.push(path);
            }
        }
    }
    go(&object_root.join(arch), &target_name, &mut hits);
    hits.sort_by(|a, b| {
        let pa = a.to_string_lossy().replace('\\', "/");
        let pb = b.to_string_lossy().replace('\\', "/");
        let ka = (pa.matches("/unopt/").count(), pa.len(), pa);
        let kb = (pb.matches("/unopt/").count(), pb.len(), pb);
        ka.cmp(&kb)
    });
    hits.into_iter().next()
}

pub fn resolve_spec(root: &Path, arch: &str, base: &str) -> Option<PathBuf> {
    let object_root = root.join(".bench/s2n-bignum");
    let direct = object_root
        .join(arch)
        .join("proofs")
        .join(format!("{base}.ml"));
    if direct.is_file() {
        return Some(direct);
    }
    let mut hits: Vec<PathBuf> = Vec::new();
    let proofs = object_root.join(arch).join("proofs");
    fn go(dir: &Path, name: &str, out: &mut Vec<PathBuf>) {
        let Ok(read) = fs::read_dir(dir) else { return };
        for entry in read.flatten() {
            let path = entry.path();
            let Ok(kind) = entry.file_type() else {
                continue;
            };
            if kind.is_dir() {
                go(&path, name, out);
            } else if kind.is_file() && path.file_name().map(|n| n == name).unwrap_or(false) {
                out.push(path);
            }
        }
    }
    go(&proofs, &format!("{base}.ml"), &mut hits);
    hits.sort_by(|a, b| {
        a.to_string_lossy()
            .replace('\\', "/")
            .cmp(&b.to_string_lossy().replace('\\', "/"))
    });
    if let Some(first) = hits.into_iter().next() {
        return Some(first);
    }
    let digests = load_proof_spec_digests(root);
    if let Some(key) = rel_or_none(root, Some(&direct)) {
        if digests.contains_key(&key) {
            return Some(direct);
        }
    }
    None
}

pub struct Selection {
    pub selected: Vec<Candidate>,
    pub candidates: Vec<Candidate>,
    pub candidate_count: usize,
    pub candidate_arm: usize,
    pub candidate_x86: usize,
}

fn select(
    root: &Path,
    rows: &[BTreeMap<String, String>],
    touched: &BTreeSet<String>,
    receipts: &[Receipt],
    op_mentions: Option<&BTreeMap<String, i64>>,
    per_arch: usize,
    excluded_tasks: &BTreeSet<String>,
    excluded_ops: &BTreeSet<String>,
) -> Selection {
    let mut candidates: Vec<Candidate> = Vec::new();
    for row in rows {
        let status = row.get("status").cloned().unwrap_or_default();
        if status == "official_accepted" {
            continue;
        }
        let task = row.get("task").cloned().unwrap_or_default();
        let op = row.get("op").cloned().unwrap_or_default();
        if excluded_tasks.contains(&task) || excluded_ops.contains(&op) {
            continue;
        }
        if touched.contains(&op) {
            continue;
        }
        let arch = row.get("arch").cloned().unwrap_or_default();
        let base = task.split('.').nth(1).unwrap_or("").to_string();
        let Some(object) = resolve_object(root, &arch, &base) else {
            continue;
        };
        let spec = resolve_spec(root, &arch, &base);
        candidates.push(Candidate {
            task,
            arch,
            op,
            family: row.get("family").cloned().unwrap_or_default(),
            object,
            spec,
            canonical: is_canonical(row),
        });
    }
    let mut groups: BTreeMap<(String, String), Group> = BTreeMap::new();
    for candidate in &candidates {
        let key = (candidate.op.clone(), candidate.family.clone());
        let group = groups.entry(key).or_default();
        if candidate.arch == "arm" {
            group.arm.push(candidate.clone());
        } else {
            group.x86.push(candidate.clone());
        }
    }
    for group in groups.values_mut() {
        group
            .arm
            .sort_by(|a, b| (!a.canonical, a.task.clone()).cmp(&(!b.canonical, b.task.clone())));
        group
            .x86
            .sort_by(|a, b| (!a.canonical, a.task.clone()).cmp(&(!b.canonical, b.task.clone())));
    }
    let mentions = |op: &str| -> i64 {
        if let Some(map) = op_mentions {
            map.get(op).copied().unwrap_or(0)
        } else {
            receipt_mentions(op, receipts) as i64
        }
    };
    let group_is_canonical = |group: &Group| -> bool {
        group.arm.iter().any(|c| c.canonical) || group.x86.iter().any(|c| c.canonical)
    };
    let mut keys: Vec<(String, String)> = groups.keys().cloned().collect();
    keys.sort_by(|a, b| {
        let ca = group_is_canonical(&groups[a]);
        let cb = group_is_canonical(&groups[b]);
        (!ca, mentions(&a.0), a.0.clone(), a.1.clone()).cmp(&(
            !cb,
            mentions(&b.0),
            b.0.clone(),
            b.1.clone(),
        ))
    });
    let mut selected_arm: Vec<Candidate> = Vec::new();
    let mut selected_x86: Vec<Candidate> = Vec::new();
    for key in keys {
        if selected_arm.len() == per_arch && selected_x86.len() == per_arch {
            break;
        }
        let group = &groups[&key];
        let can_arm = selected_arm.len() < per_arch && !group.arm.is_empty();
        let can_x86 = selected_x86.len() < per_arch && !group.x86.is_empty();
        if !can_arm && !can_x86 {
            continue;
        }
        let pick = if can_arm && can_x86 {
            if selected_arm.len() <= selected_x86.len() {
                "arm"
            } else {
                "x86"
            }
        } else if can_arm {
            "arm"
        } else {
            "x86"
        };
        if pick == "arm" {
            selected_arm.push(group.arm[0].clone());
        } else {
            selected_x86.push(group.x86[0].clone());
        }
    }
    let mut selected: Vec<Candidate> = selected_arm.into_iter().chain(selected_x86).collect();
    selected.sort_by(|a, b| a.task.cmp(&b.task));
    let candidate_count = candidates.len();
    let candidate_arm = candidates.iter().filter(|c| c.arch == "arm").count();
    let candidate_x86 = candidate_count - candidate_arm;
    Selection {
        selected,
        candidates,
        candidate_count,
        candidate_arm,
        candidate_x86,
    }
}

pub fn build_manifest(
    root: &Path,
    selection: &Selection,
    touched: &BTreeSet<String>,
    receipts: &[Receipt],
    op_mentions: Option<&BTreeMap<String, i64>>,
    per_arch: usize,
    min_distinct_ops: usize,
    excluded_tasks: &BTreeSet<String>,
    excluded_ops: &BTreeSet<String>,
    touched_source: Option<&str>,
    partial: bool,
) -> PValue {
    let selected_tasks: BTreeSet<String> =
        selection.selected.iter().map(|c| c.task.clone()).collect();
    let selected_keys: BTreeSet<(String, String)> = selection
        .selected
        .iter()
        .map(|c| (c.op.clone(), c.family.clone()))
        .collect();
    let mentions = |op: &str| -> i64 {
        if let Some(map) = op_mentions {
            map.get(op).copied().unwrap_or(0)
        } else {
            receipt_mentions(op, receipts) as i64
        }
    };
    let proof_spec_digests = load_proof_spec_digests(root);
    let mut targets: Vec<PValue> = Vec::new();
    for candidate in &selection.selected {
        let object_sha = sha256::hex_file(&candidate.object).unwrap_or_default();
        let spec_rel = match rel_or_none(root, candidate.spec.as_deref()) {
            Some(rel) => PValue::str(rel),
            None => PValue::Null,
        };
        let spec_sha = match candidate.spec.as_deref() {
            Some(spec) => match sha256_spec(spec, &proof_spec_digests) {
                Ok(sha) => PValue::str(sha),
                Err(_) => PValue::Null,
            },
            None => PValue::Null,
        };
        targets.push(PValue::obj(vec![
            ("task", PValue::str(candidate.task.clone())),
            ("arch", PValue::str(candidate.arch.clone())),
            ("op", PValue::str(candidate.op.clone())),
            ("family", PValue::str(candidate.family.clone())),
            (
                "object",
                PValue::str(rel_or_none(root, Some(&candidate.object)).unwrap_or_default()),
            ),
            ("object_sha256", PValue::str(object_sha)),
            ("spec", spec_rel),
            ("spec_sha256", spec_sha),
            ("receipt_mentions", PValue::int(mentions(&candidate.op))),
            ("excluded_reason", PValue::Null),
        ]));
    }
    let mut candidates_sorted = selection.candidates.clone();
    candidates_sorted.sort_by(|a, b| a.task.cmp(&b.task));
    let mut exclusions: Vec<PValue> = Vec::new();
    for candidate in &candidates_sorted {
        if selected_tasks.contains(&candidate.task) {
            continue;
        }
        let key = (candidate.op.clone(), candidate.family.clone());
        exclusions.push(PValue::obj(vec![
            ("task", PValue::str(candidate.task.clone())),
            ("arch", PValue::str(candidate.arch.clone())),
            ("op", PValue::str(candidate.op.clone())),
            ("family", PValue::str(candidate.family.clone())),
            (
                "excluded_reason",
                PValue::str(if selected_keys.contains(&key) {
                    "duplicate_op_family"
                } else {
                    "arch_quota_full"
                }),
            ),
        ]));
    }
    let selection_rule = PValue::obj(vec![
        (
            "source",
            PValue::str("research/axis-a/coverage.csv"),
        ),
        ("object_root", PValue::str(".bench/s2n-bignum")),
        (
            "candidate",
            PValue::str(
                "status != 'official_accepted' AND op not in touched_ops AND local object exists",
            ),
        ),
        (
            "per_arch",
            PValue::obj(vec![
                ("arm", PValue::int(per_arch as i64)),
                ("x86", PValue::int(per_arch as i64)),
            ]),
        ),
        ("min_distinct_ops", PValue::int(min_distinct_ops as i64)),
        ("unique_op_family", PValue::Bool(true)),
        (
            "preference",
            PValue::str(
                "group has a canonical task; then fewer receipt_mentions(op); then op; then family",
            ),
        ),
        (
            "within_group",
            PValue::str("first by (not canonical, task id)"),
        ),
        ("ordering", PValue::str("targets sorted by task id")),
        (
            "touched_ops_rule",
            PValue::str(
                "coverage rows with non-empty solver/provenance/construction, plus ops whose exact task id or object basename appears in research/receipts (excluding research/receipts/xcii218-sealed-targets.md, the selection record itself), plus ops whose token appears in a receipt filename",
            ),
        ),
        (
            "receipt_mentions_rule",
            PValue::str(
                "number of receipt files naming op as an alphanumeric token (case-insensitive); ordering preference only",
            ),
        ),
    ]);
    let mut manifest = PValue::obj(vec![
        (
            "generated_by",
            PValue::str("tools/select_sealed_targets.py"),
        ),
        ("selection_rule", selection_rule),
        (
            "touched_ops",
            PValue::Arr(touched.iter().map(|op| PValue::str(op.clone())).collect()),
        ),
        (
            "candidate_count",
            PValue::int(selection.candidate_count as i64),
        ),
        (
            "candidate_by_arch",
            PValue::obj(vec![
                ("arm", PValue::int(selection.candidate_arm as i64)),
                ("x86", PValue::int(selection.candidate_x86 as i64)),
            ]),
        ),
        ("targets", PValue::Arr(targets)),
        ("exclusions", PValue::Arr(exclusions)),
    ]);
    if !excluded_tasks.is_empty() {
        manifest.set(
            "excluded_tasks",
            PValue::Arr(
                excluded_tasks
                    .iter()
                    .map(|t| PValue::str(t.clone()))
                    .collect(),
            ),
        );
    }
    if !excluded_ops.is_empty() {
        manifest.set(
            "excluded_ops",
            PValue::Arr(
                excluded_ops
                    .iter()
                    .map(|t| PValue::str(t.clone()))
                    .collect(),
            ),
        );
    }
    if let Some(source) = touched_source {
        manifest.set("touched_source", PValue::str(source));
    }
    if partial {
        manifest.set("partial", PValue::Bool(true));
    }
    manifest
}

pub fn run_cli(argv: &[String]) -> i32 {
    let root = root_abs();
    let default_out = root.join("research/sealed/targets.json");
    let mut out = default_out.clone();
    let mut manifest_path = default_out.clone();
    let mut receipts_root = root.join("research/receipts");
    let mut recheck_flag = false;
    let mut per_arch: usize = N_PER_ARCH;
    let mut min_distinct_ops: usize = MIN_DISTINCT_OPS;
    let mut exclude_tasks: Vec<String> = Vec::new();
    let mut exclude_ops: Vec<String> = Vec::new();
    let mut live_touched = false;
    let mut allow_partial = false;
    let mut i = 0usize;
    let parse_usize = |value: &str| -> Option<usize> { value.parse::<usize>().ok() };
    while i < argv.len() {
        match argv[i].as_str() {
            "--out" => {
                i += 1;
                if i >= argv.len() {
                    eprintln!("select_sealed_targets: error: --out requires a value");
                    return 2;
                }
                out = PathBuf::from(&argv[i]);
            }
            "--manifest" => {
                i += 1;
                if i >= argv.len() {
                    eprintln!("select_sealed_targets: error: --manifest requires a value");
                    return 2;
                }
                manifest_path = PathBuf::from(&argv[i]);
            }
            "--receipts" => {
                i += 1;
                if i >= argv.len() {
                    eprintln!("select_sealed_targets: error: --receipts requires a value");
                    return 2;
                }
                receipts_root = PathBuf::from(&argv[i]);
            }
            "--recheck" => recheck_flag = true,
            "--per-arch" => {
                i += 1;
                if i >= argv.len() {
                    eprintln!("select_sealed_targets: error: --per-arch requires a value");
                    return 2;
                }
                match parse_usize(&argv[i]) {
                    Some(v) => per_arch = v,
                    None => {
                        eprintln!("select_sealed_targets: error: argument --per-arch: invalid int value: '{}'", argv[i]);
                        return 2;
                    }
                }
            }
            "--min-distinct-ops" => {
                i += 1;
                if i >= argv.len() {
                    eprintln!("select_sealed_targets: error: --min-distinct-ops requires a value");
                    return 2;
                }
                match parse_usize(&argv[i]) {
                    Some(v) => min_distinct_ops = v,
                    None => {
                        eprintln!("select_sealed_targets: error: argument --min-distinct-ops: invalid int value: '{}'", argv[i]);
                        return 2;
                    }
                }
            }
            "--exclude-task" => {
                i += 1;
                if i >= argv.len() {
                    eprintln!("select_sealed_targets: error: --exclude-task requires a value");
                    return 2;
                }
                exclude_tasks.push(argv[i].clone());
            }
            "--exclude-op" => {
                i += 1;
                if i >= argv.len() {
                    eprintln!("select_sealed_targets: error: --exclude-op requires a value");
                    return 2;
                }
                exclude_ops.push(argv[i].clone());
            }
            "--live-touched" => live_touched = true,
            "--allow-partial" => allow_partial = true,
            "-h" | "--help" => {
                println!("usage: select_sealed_targets [-h] [--out OUT] [--manifest MANIFEST] [--receipts DIR] [--recheck] [--per-arch N] [--min-distinct-ops N] [--exclude-task TASK] [--exclude-op OP] [--live-touched] [--allow-partial]");
                return 0;
            }
            other => {
                eprintln!("select_sealed_targets: error: unrecognized arguments: {other}");
                return 2;
            }
        }
        i += 1;
    }
    if recheck_flag {
        return recheck(&root, &manifest_path, &receipts_root);
    }
    if per_arch < 1 {
        eprintln!("select_sealed_targets: --per-arch must be >= 1");
        return 2;
    }
    let freeze_rows_path = root.join("research/sealed/coverage-at-freeze.csv");
    let freeze_evidence_path = root.join("research/sealed/freeze-epoch-evidence.json");
    let rows = if freeze_rows_path.is_file() {
        match load_rows_from(&freeze_rows_path) {
            Ok(rows) => rows,
            Err(error) => {
                eprintln!("select_sealed_targets: {error}");
                return 1;
            }
        }
    } else {
        match load_rows_from(&root.join("research/axis-a/coverage.csv")) {
            Ok(rows) => rows,
            Err(error) => {
                eprintln!("select_sealed_targets: {error}");
                return 1;
            }
        }
    };
    let frozen_evidence = if freeze_evidence_path.is_file() {
        read_json_pv(&freeze_evidence_path).ok()
    } else {
        None
    };
    let (receipts, touched, op_mentions, touched_source) = if live_touched {
        let receipts = load_receipts(&root, &receipts_root, false);
        let touched = derive_touched(&rows, &receipts);
        (receipts, touched, None, Some("live-receipts".to_string()))
    } else {
        let receipts = load_receipts(&root, &receipts_root, true);
        if let Some(evidence) = &frozen_evidence {
            let touched: BTreeSet<String> = evidence
                .get("touched_ops")
                .and_then(PValue::as_arr)
                .map(|items| {
                    items
                        .iter()
                        .map(|v| match v {
                            PValue::Str(s) => s.clone(),
                            other => py_str(other),
                        })
                        .collect()
                })
                .unwrap_or_default();
            let mut mentions: BTreeMap<String, i64> = BTreeMap::new();
            if let Some(obj) = evidence.get("op_mentions").and_then(PValue::as_obj) {
                for (op, count) in obj {
                    mentions.insert(op.clone(), count.as_i64().unwrap_or(0));
                }
            }
            (receipts, touched, Some(mentions), None)
        } else {
            let touched = derive_touched(&rows, &receipts);
            (receipts, touched, None, None)
        }
    };
    let excluded_tasks: BTreeSet<String> = exclude_tasks.iter().cloned().collect();
    let mut excluded_ops: BTreeSet<String> = exclude_ops.iter().cloned().collect();
    let rows_by_task: BTreeMap<String, &BTreeMap<String, String>> = rows
        .iter()
        .filter_map(|row| row.get("task").map(|task| (task.clone(), row)))
        .collect();
    for task in &excluded_tasks {
        if let Some(row) = rows_by_task.get(task) {
            if let Some(op) = row.get("op") {
                excluded_ops.insert(op.clone());
            }
        }
    }
    let mut effective_touched = touched.clone();
    effective_touched.extend(excluded_ops.iter().cloned());
    let selection = select(
        &root,
        &rows,
        &effective_touched,
        &receipts,
        op_mentions.as_ref(),
        per_arch,
        &excluded_tasks,
        &excluded_ops,
    );
    let arm = selection
        .selected
        .iter()
        .filter(|c| c.arch == "arm")
        .count();
    let x86 = selection.selected.len() - arm;
    let ops: BTreeSet<String> = selection.selected.iter().map(|c| c.op.clone()).collect();
    let families: BTreeSet<(String, String)> = selection
        .selected
        .iter()
        .map(|c| (c.op.clone(), c.family.clone()))
        .collect();
    if selection.selected.len() != 2 * per_arch || arm != per_arch || x86 != per_arch {
        if !allow_partial {
            eprintln!(
                "select_sealed_targets: only {} targets (arm={}, x86={}); need {per_arch}+{per_arch}",
                selection.selected.len(),
                arm,
                x86
            );
            return 2;
        }
        if arm > per_arch || x86 > per_arch {
            eprintln!(
                "select_sealed_targets: selection exceeds --per-arch cap (arm={arm}, x86={x86}, cap={per_arch})"
            );
            return 2;
        }
    }
    let partial = selection.selected.len() != 2 * per_arch || arm != per_arch || x86 != per_arch;
    if ops.len() < min_distinct_ops {
        eprintln!(
            "select_sealed_targets: only {} distinct ops; need at least {min_distinct_ops}",
            ops.len()
        );
        return 2;
    }
    if families.len() != selection.selected.len() {
        eprintln!("select_sealed_targets: duplicate (op, family) pair");
        return 2;
    }
    let manifest = build_manifest(
        &root,
        &selection,
        &effective_touched,
        &receipts,
        op_mentions.as_ref(),
        per_arch,
        min_distinct_ops,
        &excluded_tasks,
        &excluded_ops,
        touched_source.as_deref(),
        partial,
    );
    let text = json_indent2_sorted(&manifest);
    if let Err(error) = write_text(&out, &text) {
        eprintln!("select_sealed_targets: {error}");
        return 1;
    }
    println!(
        "selected {} targets ({arm} arm + {x86} x86, {} distinct ops)",
        selection.selected.len(),
        ops.len()
    );
    println!(
        "candidates {} (arm {}, x86 {}); touched ops {}",
        selection.candidate_count,
        selection.candidate_arm,
        selection.candidate_x86,
        effective_touched.len()
    );
    println!("manifest {}", out.display());
    0
}

fn py_str(value: &PValue) -> String {
    match value {
        PValue::Str(s) => s.clone(),
        PValue::Null => "None".into(),
        PValue::Bool(true) => "True".into(),
        PValue::Bool(false) => "False".into(),
        PValue::Int(n) => n.to_string(),
        PValue::UInt(n) => n.to_string(),
        _ => String::new(),
    }
}

fn recheck(root: &Path, manifest_path: &Path, receipts_root: &Path) -> i32 {
    let manifest = match read_json_pv(manifest_path) {
        Ok(doc) => doc,
        Err(error) => {
            eprintln!(
                "select_sealed_targets: cannot read {}: {error}",
                manifest_path.display()
            );
            return 2;
        }
    };
    let recorded_touched: BTreeSet<String> = manifest
        .get("touched_ops")
        .and_then(PValue::as_arr)
        .map(|items| items.iter().map(|v| py_str(v)).collect())
        .unwrap_or_default();
    let recorded_targets = match manifest.get("targets").and_then(PValue::as_arr) {
        Some(items) => items,
        None => {
            eprintln!("select_sealed_targets: manifest targets is not a list");
            return 2;
        }
    };
    let recorded_tasks: Vec<String> = recorded_targets
        .iter()
        .map(|target| py_str(target.get("task").unwrap_or(&PValue::Null)))
        .collect();
    let rule = manifest.get("selection_rule");
    let per_arch_doc = rule.and_then(|r| r.get("per_arch"));
    let per_arch = per_arch_doc
        .and_then(|p| p.get_i64("arm"))
        .map(|v| v as usize)
        .unwrap_or(N_PER_ARCH);
    let min_distinct_ops = rule
        .and_then(|r| r.get_i64("min_distinct_ops"))
        .map(|v| v as usize)
        .unwrap_or(MIN_DISTINCT_OPS);
    let excluded_tasks: BTreeSet<String> = manifest
        .get("excluded_tasks")
        .and_then(PValue::as_arr)
        .map(|items| items.iter().map(py_str).collect())
        .unwrap_or_default();
    let excluded_ops: BTreeSet<String> = manifest
        .get("excluded_ops")
        .and_then(PValue::as_arr)
        .map(|items| items.iter().map(py_str).collect())
        .unwrap_or_default();
    let live = manifest.get_str("touched_source") == Some("live-receipts");
    let partial = manifest.get_bool("partial").unwrap_or(false);
    let rows = {
        let freeze = root.join("research/sealed/coverage-at-freeze.csv");
        let path = if freeze.is_file() {
            freeze
        } else {
            root.join("research/axis-a/coverage.csv")
        };
        match load_rows_from(&path) {
            Ok(rows) => rows,
            Err(error) => {
                eprintln!("select_sealed_targets: {error}");
                return 1;
            }
        }
    };
    let frozen_evidence_path = root.join("research/sealed/freeze-epoch-evidence.json");
    let frozen_evidence = if frozen_evidence_path.is_file() {
        read_json_pv(&frozen_evidence_path).ok()
    } else {
        None
    };
    let frozen_mentions: Option<BTreeMap<String, i64>> = if live {
        None
    } else {
        frozen_evidence.as_ref().map(|evidence| {
            let mut map = BTreeMap::new();
            if let Some(obj) = evidence.get("op_mentions").and_then(PValue::as_obj) {
                for (op, count) in obj {
                    map.insert(op.clone(), count.as_i64().unwrap_or(0));
                }
            }
            map
        })
    };
    let evidence_receipts = load_receipts(root, &root.join("research/receipts"), !live);
    let selection = select(
        root,
        &rows,
        &recorded_touched,
        &evidence_receipts,
        frozen_mentions.as_ref(),
        per_arch,
        &excluded_tasks,
        &excluded_ops,
    );
    let recomputed_tasks: Vec<String> = selection.selected.iter().map(|c| c.task.clone()).collect();
    println!(
        "recheck: recorded touched ops {} (from {})",
        recorded_touched.len(),
        display_path(root, manifest_path)
    );
    let probe_receipts = load_receipts(root, receipts_root, false);
    let naive_touched = derive_touched(&rows, &probe_receipts);
    let ignored: Vec<String> = naive_touched
        .difference(&recorded_touched)
        .cloned()
        .collect();
    let mut ignored_sorted = ignored;
    ignored_sorted.sort();
    if !ignored_sorted.is_empty() {
        println!(
            "recheck: live receipts under {} would add {} touched op(s), ignored: {}",
            display_path(root, receipts_root),
            ignored_sorted.len(),
            ignored_sorted.join(", ")
        );
    } else {
        println!(
            "recheck: live receipts under {} add no touched ops",
            display_path(root, receipts_root)
        );
    }
    if recomputed_tasks != recorded_tasks {
        eprintln!("select_sealed_targets: recheck FAILED: selection changed");
        let recorded_set: BTreeSet<String> = recorded_tasks.iter().cloned().collect();
        let recomputed_set: BTreeSet<String> = recomputed_tasks.iter().cloned().collect();
        for task in recorded_set.difference(&recomputed_set) {
            eprintln!("  missing {task}");
        }
        for task in recomputed_set.difference(&recorded_set) {
            eprintln!("  added   {task}");
        }
        return 1;
    }
    let arm = selection
        .selected
        .iter()
        .filter(|c| c.arch == "arm")
        .count();
    let x86 = selection.selected.len() - arm;
    let ops: BTreeSet<String> = selection.selected.iter().map(|c| c.op.clone()).collect();
    let families: BTreeSet<(String, String)> = selection
        .selected
        .iter()
        .map(|c| (c.op.clone(), c.family.clone()))
        .collect();
    if arm > per_arch || x86 > per_arch {
        eprintln!("select_sealed_targets: recheck FAILED: exceeds the recorded cap");
        return 1;
    }
    if !partial && (arm != per_arch || x86 != per_arch) {
        eprintln!("select_sealed_targets: recheck FAILED: quota");
        return 1;
    }
    if ops.len() < min_distinct_ops {
        eprintln!("select_sealed_targets: recheck FAILED: op-diversity");
        return 1;
    }
    if families.len() != selection.selected.len() {
        eprintln!("select_sealed_targets: recheck FAILED: duplicate (op, family)");
        return 1;
    }
    println!(
        "recheck: selection unchanged: {} targets ({arm} arm + {x86} x86, {} distinct ops)",
        selection.selected.len(),
        ops.len()
    );
    0
}
