//! Shared native engine for the XCII.691 / XCII.692 / XCII.704 widened cmadd
//! generators (T11.131.7h). No Python runtime is used.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::Write;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use crate::tools::asm_mutations as am;
use crate::tools::asm_mutations::Instruction;
use crate::tools::experiment_identity::resolve_path;
use crate::tools::generate_variants as gv;
use crate::tools::gov_util;
use crate::tools::measurement_util::py_round;
use crate::tools::py_diff;
use crate::tools::py_json::{self, ParseOptions, J};
use crate::tools::sha256;
use crate::tools::xcii6_generator::{FreezeCheck, FreezeRecord};

pub const EXPERIMENT_PATHS: (&str, &str, &str) = (
    ".bench/s2n-bignum/x86/generic/bignum_cmadd.S",
    ".bench/s2n-bignum/x86/generic/bignum_cmadd.o",
    ".bench/s2n-bignum/include",
);
pub const TASK: &str = "x86.bignum_cmadd.BIGNUM_CMADD_CORRECT";
pub const THEOREM: &str = "BIGNUM_CMADD_CORRECT";
pub const OP: &str = "cmadd";
pub const ENDBR64_BYTES: u64 = 4;
pub const DEFAULT_FROZEN_QUERY: &str = ".bench/xcii522/cmadd.statement.txt";
pub const DEFAULT_EMIT: &str = "target/release/emit_x86";
pub const DEFAULT_FROZEN_JSON: &str = "research/sealed/frozen.json";
pub const DEFAULT_CARGO_LOCK: &str = "Cargo.lock";
pub const DEFAULT_S2N_OBJ_DIR: &str = ".bench/s2n-bignum/x86/generic";
pub const PRIOR_EXPERIMENTS_ROOT: &str = "research/experiments";
pub const EXPECTED_ORIGINAL_SRC_SHA256: &str =
    "01ac6659eab10b656c00859cd14ccd699d525aca3d06e7210913845973904abf";
pub const EXPECTED_ORIGINAL_OBJ_SHA256: &str =
    "88cf174aadafb4206da69ff1b3b83fcb0538da27d937f97ed5c0e7f45e8cd5f1";
pub const EXPECTED_FROZEN_QUERY_SHA256: &str =
    "662e3f9644b525584b03209822dc3aa395b8ef2c6bc943033cd4088a4a8c6ab8";
pub const EXPECTED_BASELINE_ANSWER_SHA256: &str =
    "316f7887307e617925bfa98e84acb3b5c6be8609c6542568be73ec4390412ff4";
pub const EXPECTED_BASELINE_ANSWER_BYTES: u64 = 249701;
pub const GCC: &str = "/usr/bin/gcc";
pub const AS: &str = "/usr/bin/as";
pub const OBJDUMP: &str = "/usr/bin/objdump";

pub const FIXED_ROLES: [&str; 5] = ["p", "z", "c", "n", "x"];
pub const FIXED_ABI: [(&str, &str); 5] = [
    ("p", "rdi"),
    ("z", "rsi"),
    ("c", "r9"),
    ("n", "rcx"),
    ("x", "r8"),
];
pub const FREE_ROLES: [&str; 3] = ["i", "h", "r"];
pub const ORIGINAL_FREE: [(&str, &str); 3] = [("i", "r10"), ("h", "r11"), ("r", "rbx")];
pub const ORIGINAL_SAVE_SLOT: &str = "rbx";
pub const X86_GPR64: [&str; 16] = [
    "rax", "rbx", "rcx", "rdx", "rsi", "rdi", "rbp", "rsp", "r8", "r9", "r10", "r11", "r12", "r13",
    "r14", "r15",
];
pub const CALLER_SAVED: [&str; 9] = ["rax", "rcx", "rdx", "rsi", "rdi", "r8", "r9", "r10", "r11"];
pub const CALLEE_SAVED: [&str; 6] = ["rbx", "rbp", "r12", "r13", "r14", "r15"];
pub const FIXED_ABI_AND_BODY_REGS: [&str; 10] = [
    "rax", "rdi", "rsi", "rcx", "rdx", "r8", "r9", "rsp", "rbp", "rip",
];
pub const ALIAS32: [(&str, &str); 16] = [
    ("rax", "eax"),
    ("rbx", "ebx"),
    ("rcx", "ecx"),
    ("rdx", "edx"),
    ("rsi", "esi"),
    ("rdi", "edi"),
    ("rbp", "ebp"),
    ("rsp", "esp"),
    ("r8", "r8d"),
    ("r9", "r9d"),
    ("r10", "r10d"),
    ("r11", "r11d"),
    ("r12", "r12d"),
    ("r13", "r13d"),
    ("r14", "r14d"),
    ("r15", "r15d"),
];
pub const MUTABLE_DEFINE_NAMES: [&str; 5] = ["i", "h", "r", "hshort", "ishort"];
pub const ALL_FLAGS: [&str; 6] = ["AF", "CF", "OF", "PF", "SF", "ZF"];

pub struct WidenedConfig {
    pub experiment: &'static str,
    pub tag: &'static str,
    pub tool_name: &'static str,
    pub seed_register: i64,
    pub seed_substitution: i64,
    pub seed_substitution_active: bool,
    pub prior_seeds: &'static [i64],
    pub register_target: usize,
    pub substitution_target: usize,
    pub expected_frozen_json_sha256: &'static str,
    pub expected_emitter_sha256: &'static str,
    pub expected_cargo_lock_sha256: &'static str,
    pub default_out_rel: &'static str,
    pub default_manifest_rel: &'static str,
    pub operators: &'static [&'static str],
    pub statement_adaptation: bool,
    pub manifest_task: &'static str,
    pub fresh_seed_note: &'static str,
    pub prior_manifests_note: &'static str,
    pub register_description: &'static str,
    pub substitution_description: &'static str,
}

#[derive(Debug)]
pub enum WError {
    Die(String),
    Runtime(String),
}

impl WError {
    pub fn runtime(message: impl Into<String>) -> Self {
        WError::Runtime(message.into())
    }
}

impl From<std::io::Error> for WError {
    fn from(error: std::io::Error) -> Self {
        WError::Runtime(error.to_string())
    }
}

pub type WResult<T> = Result<T, WError>;

pub fn die<T>(message: impl Into<String>) -> WResult<T> {
    Err(WError::Die(message.into()))
}

pub fn sha256_bytes(data: &[u8]) -> String {
    sha256::hex(data)
}

pub fn sha256_file(path: &Path) -> WResult<String> {
    sha256::hex_file(path).map_err(WError::Runtime)
}

pub fn rel(repo: &Path, path: &Path) -> String {
    let resolved = resolve_path(path);
    let root_resolved = resolve_path(repo);
    match resolved.strip_prefix(&root_resolved) {
        Ok(rest) => rest.to_string_lossy().replace('\\', "/"),
        Err(_) => path.to_string_lossy().to_string(),
    }
}

pub fn abspath(repo: &Path, value: &str) -> PathBuf {
    let given = Path::new(value);
    if given.is_absolute() {
        resolve_path(given)
    } else {
        resolve_path(&repo.join(value))
    }
}

fn need_file(path: &Path, label: &str) -> WResult<()> {
    if !path.is_file() {
        return die(format!("missing input {label}: {}", path.display()));
    }
    Ok(())
}

fn need_tool(path: &Path, label: &str) -> WResult<()> {
    let executable = path.is_file()
        && fs::metadata(path)
            .map(|m| m.permissions().mode() & 0o111 != 0)
            .unwrap_or(false);
    if !executable {
        return die(format!("missing executable {label}: {}", path.display()));
    }
    Ok(())
}

fn read_json(path: &Path) -> WResult<J> {
    let text = fs::read_to_string(path)
        .map_err(|e| WError::Runtime(format!("cannot read {}: {e}", path.display())))?;
    py_json::parse(&text, ParseOptions::relaxed())
        .map_err(|e| WError::Runtime(format!("{}: {e:?}", path.display())))
}

fn get_str<'a>(obj: &'a J, key: &str) -> Option<&'a str> {
    obj.get(key).and_then(J::as_str)
}

fn get_i64(obj: &J, key: &str) -> Option<i64> {
    obj.get(key).and_then(J::as_i64)
}

fn get_bool(obj: &J, key: &str) -> Option<bool> {
    obj.get(key).and_then(J::as_bool)
}

fn py_list_str(items: &[String]) -> String {
    format!(
        "[{}]",
        items
            .iter()
            .map(|s| gov_util::py_repr(s))
            .collect::<Vec<_>>()
            .join(", ")
    )
}

// ---------------------------------------------------------------------------
// Prior manifests
// ---------------------------------------------------------------------------

#[derive(Clone)]
pub struct ManifestMeta {
    pub path: String,
    pub sha256: String,
    pub digests_count: usize,
}

pub struct PriorDigests {
    pub per_file: Vec<(String, BTreeSet<String>)>,
    pub sources: BTreeMap<String, BTreeSet<String>>,
    pub metadata: Vec<(String, ManifestMeta)>,
    pub paths: Vec<PathBuf>,
}

fn digits64(value: &str) -> bool {
    value.len() == 64
        && value
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

fn collect_digests(node: &J, found: &mut BTreeSet<String>) {
    match node {
        J::Obj(members) => {
            for (key, value) in members {
                if (key == "object_sha256" || key == "object_sha") {
                    if let J::Str(text) = value {
                        if digits64(text) {
                            found.insert(text.clone());
                            continue;
                        }
                    }
                    collect_digests(value, found);
                } else {
                    collect_digests(value, found);
                }
            }
        }
        J::Arr(items) => {
            for item in items {
                collect_digests(item, found);
            }
        }
        _ => {}
    }
}

fn walk_json(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    let mut paths: Vec<PathBuf> = entries.flatten().map(|e| e.path()).collect();
    paths.sort();
    for path in paths {
        if path.is_dir() {
            walk_json(&path, out);
        } else if path.is_file() && path.extension().and_then(|e| e.to_str()) == Some("json") {
            out.push(path);
        }
    }
}

pub fn prior_manifest_paths(repo: &Path, own_dir: &Path) -> Vec<PathBuf> {
    let exps = repo.join(PRIOR_EXPERIMENTS_ROOT);
    let mut paths = Vec::new();
    let own = resolve_path(own_dir);
    let Ok(entries) = fs::read_dir(&exps) else {
        return paths;
    };
    let mut dirs: Vec<PathBuf> = entries
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            p.is_dir()
                && p.file_name()
                    .and_then(|n| n.to_str())
                    .map(|n| n.starts_with("xcii"))
                    .unwrap_or(false)
        })
        .collect();
    dirs.sort();
    for dir in dirs {
        let mut found = Vec::new();
        walk_json(&dir, &mut found);
        for path in found {
            let resolved = resolve_path(&path);
            if resolved.strip_prefix(&own).is_ok() {
                continue;
            }
            paths.push(path);
        }
    }
    paths.sort();
    paths
}

pub fn load_prior_digest_sources(
    repo: &Path,
    own_dir: &Path,
    paths_opt: Option<&[PathBuf]>,
) -> WResult<PriorDigests> {
    let paths: Vec<PathBuf> = match paths_opt {
        Some(list) => list.to_vec(),
        None => prior_manifest_paths(repo, own_dir),
    };
    if paths.is_empty() {
        return die("no prior experiment JSON manifests found for dedupe");
    }
    let mut per_file: Vec<(String, BTreeSet<String>)> = Vec::new();
    let mut sources: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    let mut metadata: Vec<(String, ManifestMeta)> = Vec::new();
    for path in &paths {
        let data = read_json(path)?;
        let mut digests = BTreeSet::new();
        collect_digests(&data, &mut digests);
        let rel_path = rel(repo, path);
        metadata.push((
            rel_path.clone(),
            ManifestMeta {
                path: rel_path.clone(),
                sha256: sha256_file(path)?,
                digests_count: digests.len(),
            },
        ));
        if digests.is_empty() {
            continue;
        }
        per_file.push((rel_path.clone(), digests.clone()));
        for sha in digests {
            sources.entry(sha).or_default().insert(rel_path.clone());
        }
    }
    if sources.is_empty() {
        return die("no object digests found in prior experiment manifests");
    }
    Ok(PriorDigests {
        per_file,
        sources,
        metadata,
        paths,
    })
}

// ---------------------------------------------------------------------------
// Freeze verification
// ---------------------------------------------------------------------------

pub fn verify_frozen(config: &WidenedConfig, repo: &Path) -> WResult<FreezeRecord> {
    let frozen_json = repo.join(DEFAULT_FROZEN_JSON);
    let frozen_sha = sha256_file(&frozen_json)?;
    if frozen_sha != config.expected_frozen_json_sha256 {
        return die(format!(
            "research/sealed/frozen.json sha256 {frozen_sha} differs from the frozen digest {}",
            config.expected_frozen_json_sha256
        ));
    }
    let frozen = read_json(&frozen_json)?;
    let mut bins: BTreeMap<String, J> = BTreeMap::new();
    if let Some(entries) = frozen.get("engine_binaries").and_then(J::as_arr) {
        for entry in entries {
            if let Some(name) = get_str(entry, "name") {
                bins.insert(name.to_string(), entry.clone());
            }
        }
    }
    let emit_x86 = bins
        .get("emit_x86")
        .cloned()
        .ok_or_else(|| WError::Runtime("frozen.json missing emit_x86".into()))?;
    let emit = bins
        .get("emit")
        .cloned()
        .ok_or_else(|| WError::Runtime("frozen.json missing emit".into()))?;
    let lock = frozen
        .get("cargo_lock")
        .cloned()
        .ok_or_else(|| WError::Runtime("frozen.json missing cargo_lock".into()))?;
    let mut checks: Vec<FreezeCheck> = Vec::new();
    let mut add = |path: PathBuf, meta: &J, label: &str| -> WResult<()> {
        let expected_sha = get_str(meta, "sha256").unwrap_or("").to_string();
        let expected_bytes = get_i64(meta, "bytes");
        let live_sha = sha256_file(&path)?;
        let live_bytes = fs::metadata(&path)
            .map_err(|e| WError::Runtime(format!("{}: {e}", path.display())))?
            .len() as i64;
        let mut ok = live_sha == expected_sha;
        if let Some(bytes) = expected_bytes {
            ok = ok && live_bytes == bytes;
        }
        checks.push(FreezeCheck {
            label: label.to_string(),
            path: rel(repo, &path),
            expected_sha256: expected_sha,
            live_sha256: live_sha,
            expected_bytes,
            live_bytes,
            match_ok: ok,
        });
        Ok(())
    };
    let emit_x86_path = repo.join(get_str(&emit_x86, "path").unwrap_or(""));
    let emit_path = repo.join(get_str(&emit, "path").unwrap_or(""));
    add(emit_x86_path.clone(), &emit_x86, "emit_x86")?;
    add(emit_path.clone(), &emit, "emit")?;
    add(repo.join(DEFAULT_CARGO_LOCK), &lock, "Cargo.lock")?;
    if !checks.iter().all(|c| c.match_ok) {
        let bad: Vec<String> = checks
            .iter()
            .filter(|c| !c.match_ok)
            .map(|c| c.label.clone())
            .collect();
        return die(format!(
            "live freeze does not match {}: {}",
            rel(repo, &frozen_json),
            bad.join(", ")
        ));
    }
    let emit_path_real = repo.join(DEFAULT_EMIT);
    if sha256_file(&emit_path_real)? != config.expected_emitter_sha256 {
        return die("emit_x86 does not match the frozen sha256 in the brief");
    }
    if sha256_file(&repo.join(DEFAULT_CARGO_LOCK))? != config.expected_cargo_lock_sha256 {
        return die("Cargo.lock does not match the frozen sha256 in the brief");
    }
    let rev = Command::new("git")
        .arg("--no-pager")
        .arg("rev-parse")
        .arg("HEAD")
        .current_dir(repo)
        .output();
    let git_revision = match rev {
        Ok(out) if out.status.success() => {
            Some(String::from_utf8_lossy(&out.stdout).trim().to_string())
        }
        _ => None,
    };
    Ok(FreezeRecord {
        frozen_json: rel(repo, &frozen_json),
        frozen_json_sha256: frozen_sha,
        git_revision,
        checks,
    })
}

// ---------------------------------------------------------------------------
// Layout and generated query
// ---------------------------------------------------------------------------

pub struct ExactLayout {
    pub ret_full: u64,
    pub ret_stripped: u64,
    pub text_size: u64,
    pub span: u64,
    pub entry_label: u64,
    pub exit_label: u64,
    pub epilogue_pop_count: usize,
    pub epilogue_pops: Vec<String>,
    pub instruction_count: usize,
}

fn disassemble_object(obj_path: &Path) -> WResult<Vec<(u64, String)>> {
    let output = Command::new(OBJDUMP)
        .arg("-d")
        .arg("--no-show-raw-insn")
        .arg(obj_path)
        .output()
        .map_err(|e| WError::Runtime(format!("objdump failed for {}: {e}", obj_path.display())))?;
    if !output.status.success() {
        return Err(WError::Runtime(format!(
            "objdump failed for {}: {}",
            obj_path.display(),
            String::from_utf8_lossy(&output.stderr)
        )));
    }
    let re = crate::tools::measurement_regex::Regex::new(r"^\s*([0-9a-f]+):\s+([A-Za-z0-9_.]+)")
        .map_err(WError::Runtime)?;
    let text = String::from_utf8_lossy(&output.stdout);
    let mut instructions = Vec::new();
    for line in text.lines() {
        if let Some(m) = re.match_anchored(line) {
            let addr = u64::from_str_radix(m.group(line, 1).unwrap_or("0"), 16).unwrap_or(0);
            let mnem = m.group(line, 2).unwrap_or("").to_lowercase();
            instructions.push((addr, mnem));
        }
    }
    if instructions.is_empty() {
        return Err(WError::Runtime(format!(
            "{}: no decoded instructions",
            obj_path.display()
        )));
    }
    Ok(instructions)
}

pub fn decode_layout_exact(obj_path: &Path, require_adapted: bool) -> WResult<ExactLayout> {
    let instructions = disassemble_object(obj_path)?;
    let (first_addr, first_mnem) = &instructions[0];
    if first_mnem != "endbr64" || *first_addr != 0 {
        return Err(WError::Runtime(format!(
            "{}: expected leading endbr64 at 0, got {first_mnem} at {first_addr:#x}",
            obj_path.display()
        )));
    }
    let trimmed: Vec<(u64, String)> = instructions
        .iter()
        .skip(1)
        .filter(|(addr, _)| *addr >= ENDBR64_BYTES)
        .map(|(addr, mnem)| (addr - ENDBR64_BYTES, mnem.clone()))
        .collect();
    let ret_positions: Vec<usize> = trimmed
        .iter()
        .enumerate()
        .filter(|(_, (_, mnem))| mnem == "ret" || mnem == "retq")
        .map(|(i, _)| i)
        .collect();
    if ret_positions.len() != 1 {
        return Err(WError::Runtime(format!(
            "{}: expected exactly one ret, found {}",
            obj_path.display(),
            ret_positions.len()
        )));
    }
    let ret_index = ret_positions[0];
    let ret_stripped = trimmed[ret_index].0;
    let mut entry_label = 1u64;
    if require_adapted {
        if trimmed.is_empty() || !trimmed[0].1.starts_with("push") {
            let head: Vec<&(u64, String)> = trimmed.iter().take(1).collect();
            return Err(WError::Runtime(format!(
                "{}: expected a leading push prologue, got {:?}",
                obj_path.display(),
                head.iter()
                    .map(|(a, m)| format!("({a}, {m:?})"))
                    .collect::<Vec<_>>()
            )));
        }
        if trimmed.len() < 2 || trimmed[1].0 <= trimmed[0].0 {
            return Err(WError::Runtime(format!(
                "{}: cannot decode the entry offset after the push",
                obj_path.display()
            )));
        }
        entry_label = trimmed[1].0 - trimmed[0].0;
    }
    let mut popped: Vec<(u64, String)> = Vec::new();
    let mut walk = ret_index as i64 - 1;
    while walk >= 0 && trimmed[walk as usize].1.starts_with("pop") {
        popped.push(trimmed[walk as usize].clone());
        walk -= 1;
    }
    popped.reverse();
    let epilogue_start = popped.first().map(|v| v.0).unwrap_or(ret_stripped);
    let ret_full = ret_stripped + ENDBR64_BYTES;
    Ok(ExactLayout {
        ret_full,
        ret_stripped,
        text_size: ret_full + 1,
        span: ret_stripped + 1,
        entry_label,
        exit_label: epilogue_start,
        epilogue_pop_count: popped.len(),
        epilogue_pops: popped.iter().map(|(_, m)| m.clone()).collect(),
        instruction_count: trimmed.len(),
    })
}

fn span_tokens(text: &str) -> Vec<u64> {
    let re = crate::tools::measurement_regex::Regex::new(r"\(word pc,(0x[0-9a-f]+)\)").unwrap();
    re.find_iter(text)
        .iter()
        .filter_map(|m| {
            m.group(text, 1)
                .and_then(|s| u64::from_str_radix(&s[2..], 16).ok())
        })
        .collect()
}

fn rip_tokens(text: &str) -> Vec<u64> {
    let re = crate::tools::measurement_regex::Regex::new(
        r"read RIP s = word\s*\(\s*pc\s*\+\s*(0x[0-9a-f]+)\s*\)",
    )
    .unwrap();
    re.find_iter(text)
        .iter()
        .filter_map(|m| {
            m.group(text, 1)
                .and_then(|s| u64::from_str_radix(&s[2..], 16).ok())
        })
        .collect()
}

pub fn parse_query_layout(text: &str) -> WResult<(u64, u64, u64)> {
    let spans = span_tokens(text);
    if spans.len() != 1 {
        return Err(WError::Runtime(format!(
            "expected one (word pc,0x...) span token, found {}",
            py_list_str(&spans.iter().map(|v| v.to_string()).collect::<Vec<_>>())
        )));
    }
    let rips = rip_tokens(text);
    if rips.len() != 2 {
        return Err(WError::Runtime(format!(
            "expected two read-RIP offset tokens, found {}",
            py_list_str(&rips.iter().map(|v| v.to_string()).collect::<Vec<_>>())
        )));
    }
    let (entry, exit_label) = (rips[0], rips[1]);
    if entry == 0 {
        return Err(WError::Runtime(format!(
            "expected a positive entry offset after the push, found 0x{entry:x}"
        )));
    }
    Ok((spans[0], entry, exit_label))
}

pub fn parse_frozen_layout_plain(text: &str) -> WResult<(u64, u64)> {
    let (span, entry, exit) = parse_query_layout(text)?;
    if entry != 1 {
        return Err(WError::Runtime(format!(
            "expected entry pc + 0x1, found 0x{entry:x}"
        )));
    }
    Ok((span, exit))
}

pub fn parse_maychange_register_list(text: &str) -> WResult<(String, Vec<String>)> {
    let re = crate::tools::measurement_regex::Regex::new(r"(MAYCHANGE \[)([^\]]*)(\])")
        .map_err(WError::Runtime)?;
    let mut matches = Vec::new();
    for m in re.find_iter(text) {
        let full = m.group(text, 0).unwrap_or("").to_string();
        let inner = m.group(text, 2).unwrap_or("");
        let names: Vec<String> = inner
            .split(';')
            .map(|p| p.trim().to_string())
            .filter(|p| !p.is_empty())
            .collect();
        if names.iter().any(|n| n.to_uppercase() == "RIP") {
            matches.push((full, names));
        }
    }
    if matches.len() != 1 {
        return Err(WError::Runtime(format!(
            "expected one MAYCHANGE register-clobber list containing RIP, found {}",
            matches.len()
        )));
    }
    Ok(matches.remove(0))
}

pub fn generate_query_plain(frozen_text: &str, span: u64, exit_label: u64) -> WResult<String> {
    let (old_span, old_exit) = parse_frozen_layout_plain(frozen_text)?;
    let span_token = format!("(word pc,0x{old_span:x})");
    let exit_token = format!("pc + 0x{old_exit:x}");
    if frozen_text.matches(&span_token).count() != 1
        || frozen_text.matches(&exit_token).count() != 1
    {
        return Err(WError::Runtime(
            "frozen layout tokens are not unique".to_string(),
        ));
    }
    let query = frozen_text
        .replace(&span_token, &format!("(word pc,0x{span:x})"))
        .replace(&exit_token, &format!("pc + 0x{exit_label:x}"));
    let old_lines = gov_util::splitlines_py(frozen_text);
    let new_lines = gov_util::splitlines_py(&query);
    if new_lines.len() != old_lines.len() {
        return Err(WError::Runtime(
            "generated query changed the line count".to_string(),
        ));
    }
    let changed = old_lines
        .iter()
        .zip(new_lines.iter())
        .filter(|(a, b)| a != b)
        .count();
    let same = span == old_span && exit_label == old_exit;
    if changed != if same { 0 } else { 2 } {
        return Err(WError::Runtime(format!(
            "generated query changed {changed} lines"
        )));
    }
    let (new_span, new_exit) = parse_frozen_layout_plain(&query)?;
    if new_span != span || new_exit != exit_label {
        return Err(WError::Runtime(
            "generated query layout numerals did not round-trip".to_string(),
        ));
    }
    let reverse = query
        .replace(&format!("(word pc,0x{span:x})"), &span_token)
        .replace(&format!("pc + 0x{exit_label:x}"), &exit_token);
    if reverse != frozen_text {
        return Err(WError::Runtime(
            "generated query changed terms other than the two layout numerals".to_string(),
        ));
    }
    Ok(query)
}

pub fn generate_query_adapted(
    frozen_text: &str,
    span: u64,
    exit_label: u64,
    entry_label: u64,
    maychange_add_regs: &[String],
) -> WResult<String> {
    let (old_span, old_entry, old_exit) = parse_query_layout(frozen_text)?;
    let span_token = format!("(word pc,0x{old_span:x})");
    let entry_token = format!("word(pc + 0x{old_entry:x})");
    let exit_token = format!("word(pc + 0x{old_exit:x})");
    if frozen_text.matches(&span_token).count() != 1
        || frozen_text.matches(&entry_token).count() != 1
        || frozen_text.matches(&exit_token).count() != 1
    {
        return Err(WError::Runtime(
            "frozen layout tokens are not unique".to_string(),
        ));
    }
    let (old_maychange_text, old_maychange) = parse_maychange_register_list(frozen_text)?;
    let mut added: Vec<String> = Vec::new();
    for reg in maychange_add_regs {
        let name = reg.trim().to_uppercase();
        if name.is_empty() || name.chars().any(|c| "[]; ".contains(c)) {
            return Err(WError::Runtime(format!(
                "invalid MAYCHANGE register {}",
                gov_util::py_repr(reg)
            )));
        }
        if !old_maychange.contains(&name) && !added.contains(&name) {
            added.push(name);
        }
    }
    added.sort();
    let mut new_maychange = old_maychange.clone();
    new_maychange.extend(added);
    // Python uses may_match.group(1) + "; ".join(new_maychange) + group(3).
    let prefix = "MAYCHANGE [";
    let suffix = "]";
    let new_maychange_text = format!("{prefix}{}{suffix}", new_maychange.join("; "));
    let query = frozen_text
        .replace(&span_token, &format!("(word pc,0x{span:x})"))
        .replace(&entry_token, &format!("word(pc + 0x{entry_label:x})"))
        .replace(&exit_token, &format!("word(pc + 0x{exit_label:x})"))
        .replace(&old_maychange_text, &new_maychange_text);
    if gov_util::splitlines_py(&query).len() != gov_util::splitlines_py(frozen_text).len() {
        return Err(WError::Runtime(
            "generated query changed the line count".to_string(),
        ));
    }
    let old_lines = gov_util::splitlines_py(frozen_text);
    let new_lines = gov_util::splitlines_py(&query);
    let changed_lines: Vec<usize> = old_lines
        .iter()
        .zip(new_lines.iter())
        .enumerate()
        .filter(|(_, (a, b))| a != b)
        .map(|(i, _)| i + 1)
        .collect();
    let mut expected_changed: BTreeSet<usize> = BTreeSet::new();
    for (i, line) in old_lines.iter().enumerate() {
        let num = i + 1;
        if span != old_span && line.contains(&span_token) {
            expected_changed.insert(num);
        }
        if entry_label != old_entry && line.contains(&entry_token) {
            expected_changed.insert(num);
        }
        if exit_label != old_exit && line.contains(&exit_token) {
            expected_changed.insert(num);
        }
        if new_maychange != old_maychange && line.contains(&old_maychange_text) {
            expected_changed.insert(num);
        }
    }
    let changed_set: BTreeSet<usize> = changed_lines.iter().copied().collect();
    if changed_set != expected_changed {
        return Err(WError::Runtime(format!(
            "generated query changed lines {:?}, expected {:?}",
            changed_lines,
            expected_changed.iter().copied().collect::<Vec<_>>()
        )));
    }
    let (new_span, new_entry, new_exit) = parse_query_layout(&query)?;
    if (new_span, new_entry, new_exit) != (span, entry_label, exit_label) {
        return Err(WError::Runtime(
            "generated query layout numerals did not round-trip".to_string(),
        ));
    }
    let (_, new_maychange_round) = parse_maychange_register_list(&query)?;
    if new_maychange_round != new_maychange {
        return Err(WError::Runtime(
            "generated query MAYCHANGE list did not round-trip".to_string(),
        ));
    }
    if old_maychange
        .iter()
        .any(|r| !new_maychange_round.contains(r))
    {
        return Err(WError::Runtime(
            "generated query removed an original MAYCHANGE register".to_string(),
        ));
    }
    let mut reverse = query
        .replace(&format!("(word pc,0x{span:x})"), &span_token)
        .replace(&format!("word(pc + 0x{entry_label:x})"), &entry_token)
        .replace(&format!("word(pc + 0x{exit_label:x})"), &exit_token)
        .replace(&new_maychange_text, &old_maychange_text);
    if reverse != frozen_text {
        let _ = &mut reverse;
        return Err(WError::Runtime(
            "generated query changed terms other than the layout and MAYCHANGE clobbers"
                .to_string(),
        ));
    }
    Ok(query)
}

// ---------------------------------------------------------------------------
// Register pool, rewriting and specs
// ---------------------------------------------------------------------------

pub fn alias32(reg: &str) -> WResult<&'static str> {
    ALIAS32
        .iter()
        .find(|(k, _)| *k == reg)
        .map(|(_, v)| *v)
        .ok_or_else(|| WError::Runtime(format!("no 32-bit alias known for register {reg}")))
}

#[derive(Clone, PartialEq, Eq)]
pub struct RoleMap {
    pub i: String,
    pub h: String,
    pub r: String,
}

impl RoleMap {
    pub fn to_json(&self) -> J {
        J::obj(vec![
            ("i".to_string(), J::str(self.i.clone())),
            ("h".to_string(), J::str(self.h.clone())),
            ("r".to_string(), J::str(self.r.clone())),
        ])
    }
    pub fn values(&self) -> Vec<String> {
        vec![self.i.clone(), self.h.clone(), self.r.clone()]
    }
    pub fn get(&self, role: &str) -> Option<&str> {
        match role {
            "i" => Some(&self.i),
            "h" => Some(&self.h),
            "r" => Some(&self.r),
            _ => None,
        }
    }
}

#[derive(Clone)]
pub struct Assignment {
    pub role_map: RoleMap,
    pub save_slot: String,
}

pub struct PoolInfo {
    pub fixed_abi_bindings: Vec<(String, String)>,
    pub fixed_registers: Vec<String>,
    pub allocatable_pool: Vec<String>,
    pub caller_saved_pool: Vec<String>,
    pub callee_saved_pool: Vec<String>,
    pub existing_save_slots: Vec<String>,
    pub save_slot_capacity: usize,
    pub alias32: Vec<(String, String)>,
    pub safe_assignments: Vec<Assignment>,
}

impl PoolInfo {
    pub fn to_json(&self) -> J {
        J::obj(vec![
            (
                "x86_gpr64".to_string(),
                J::Arr(X86_GPR64.iter().map(|s| J::str(*s)).collect()),
            ),
            (
                "fixed_abi_bindings".to_string(),
                J::obj(
                    self.fixed_abi_bindings
                        .iter()
                        .map(|(k, v)| (k.clone(), J::str(v.clone())))
                        .collect::<Vec<_>>(),
                ),
            ),
            (
                "fixed_reasoning".to_string(),
                J::str("ABI/statement bindings p/z/c/n/x; mul and return scratch rax/rdx observed in the object body; rsp/rip instruction/stack pointers; rbp reserved by the cmadd emitter CMADD_FIXED_ABI_REGS"),
            ),
            (
                "fixed_registers".to_string(),
                J::Arr(self.fixed_registers.iter().map(|s| J::str(s.clone())).collect()),
            ),
            (
                "allocatable_pool".to_string(),
                J::Arr(self.allocatable_pool.iter().map(|s| J::str(s.clone())).collect()),
            ),
            (
                "caller_saved_pool".to_string(),
                J::Arr(self.caller_saved_pool.iter().map(|s| J::str(s.clone())).collect()),
            ),
            (
                "callee_saved_pool".to_string(),
                J::Arr(self.callee_saved_pool.iter().map(|s| J::str(s.clone())).collect()),
            ),
            (
                "existing_save_slots".to_string(),
                J::Arr(self.existing_save_slots.iter().map(|s| J::str(s.clone())).collect()),
            ),
            ("save_slot_capacity".to_string(), J::int(self.save_slot_capacity as i64)),
            (
                "alias32".to_string(),
                J::obj(
                    self.alias32
                        .iter()
                        .map(|(k, v)| (k.clone(), J::str(v.clone())))
                        .collect::<Vec<_>>(),
                ),
            ),
            (
                "safe_assignments_total".to_string(),
                J::int(self.safe_assignments.len() as i64),
            ),
            (
                "safe_assignments".to_string(),
                J::Arr(
                    self.safe_assignments
                        .iter()
                        .map(|a| {
                            J::obj(vec![
                                ("role_map".to_string(), a.role_map.to_json()),
                                ("save_slot".to_string(), J::str(a.save_slot.clone())),
                            ])
                        })
                        .collect(),
                ),
            ),
        ])
    }
}

fn permutations_of3<T: Clone>(items: &[T]) -> Vec<[T; 3]> {
    let mut out = Vec::new();
    for i in 0..3 {
        for j in 0..3 {
            if j == i {
                continue;
            }
            for k in 0..3 {
                if k == i || k == j {
                    continue;
                }
                out.push([items[i].clone(), items[j].clone(), items[k].clone()]);
            }
        }
    }
    out
}

pub fn decode_register_pool(source_text: &str, obj_path: &Path) -> WResult<PoolInfo> {
    let fixed_define_re =
        crate::tools::measurement_regex::Regex::new(r"^\s*#define\s+([a-z][a-z0-9]*)\s+(\S+)\s*$")
            .map_err(WError::Runtime)?;
    let mut source_fixed: Vec<(String, String)> = Vec::new();
    for line in source_text.lines() {
        if let Some(m) = fixed_define_re.match_anchored(line) {
            let name = m.group(line, 1).unwrap_or("");
            if FIXED_ROLES.contains(&name) {
                source_fixed.push((name.to_string(), m.group(line, 2).unwrap_or("").to_string()));
            }
        }
    }
    let expected_map: BTreeMap<&str, &str> = FIXED_ABI.iter().copied().collect();
    let got_map: BTreeMap<String, String> = source_fixed.iter().cloned().collect();
    let matches_abi = got_map.len() == expected_map.len()
        && expected_map
            .iter()
            .all(|(k, v)| got_map.get(*k).map(|s| s.as_str()) == Some(*v));
    if !matches_abi {
        let rendered = format!(
            "{{{}}}",
            source_fixed
                .iter()
                .map(|(k, v)| format!("{}: {}", gov_util::py_repr(k), gov_util::py_repr(v)))
                .collect::<Vec<_>>()
                .join(", ")
        );
        return Err(WError::Runtime(format!(
            "source fixed role defines differ from expected ABI: {rendered}"
        )));
    }
    let insn_re =
        crate::tools::measurement_regex::Regex::new(r"^\s*([0-9a-f]+):\s+([A-Za-z0-9_.]+)\s*(.*)$")
            .map_err(WError::Runtime)?;
    let output = Command::new(OBJDUMP)
        .arg("-d")
        .arg("--no-show-raw-insn")
        .arg(obj_path)
        .output()
        .map_err(|e| WError::Runtime(format!("objdump failed for {}: {e}", obj_path.display())))?;
    if !output.status.success() {
        return Err(WError::Runtime(format!(
            "objdump failed for {}: {}",
            obj_path.display(),
            String::from_utf8_lossy(&output.stderr)
        )));
    }
    let text = String::from_utf8_lossy(&output.stdout);
    let mut pushed_regs = Vec::new();
    for line in text.lines() {
        let Some(m) = insn_re.match_anchored(line) else {
            continue;
        };
        let mnem = m.group(line, 2).unwrap_or("").to_lowercase();
        let rest = m.group(line, 3).unwrap_or("").trim();
        if matches!(mnem.as_str(), "push" | "pushq" | "pop" | "popq") {
            let mut op = rest.trim().to_string();
            if let Some(stripped) = op.strip_prefix('%') {
                op = stripped.to_string();
            }
            op = op.to_lowercase();
            if mnem.starts_with("push") {
                pushed_regs.push(op);
            }
        }
    }
    if pushed_regs.is_empty() {
        return Err(WError::Runtime(
            "object has no prologue push save slot".to_string(),
        ));
    }
    if pushed_regs
        .iter()
        .any(|r| !CALLEE_SAVED.contains(&r.as_str()))
    {
        return Err(WError::Runtime(format!(
            "unexpected non-callee-saved push slots: {}",
            py_list_str(&pushed_regs)
        )));
    }
    let mut fixed: BTreeSet<String> = FIXED_ABI_AND_BODY_REGS
        .iter()
        .map(|s| (*s).to_string())
        .collect();
    for (_, value) in &source_fixed {
        fixed.insert(value.clone());
    }
    let allocatable: Vec<String> = X86_GPR64
        .iter()
        .filter(|r| !fixed.contains(**r) && **r != "rsp" && **r != "rip")
        .map(|s| (*s).to_string())
        .collect();
    let caller_saved: Vec<String> = allocatable
        .iter()
        .filter(|r| CALLER_SAVED.contains(&r.as_str()))
        .cloned()
        .collect();
    let callee_saved: Vec<String> = allocatable
        .iter()
        .filter(|r| CALLEE_SAVED.contains(&r.as_str()))
        .cloned()
        .collect();
    let slots_set: BTreeSet<String> = pushed_regs.iter().cloned().collect();
    let capacity = slots_set.len();
    if capacity != 1 {
        return Err(WError::Runtime(format!(
            "expected one save slot, decoded {}",
            py_list_str(&pushed_regs)
        )));
    }
    if caller_saved.len() != 2 {
        return Err(WError::Runtime(format!(
            "expected two allocatable caller-saved regs, got {}",
            py_list_str(&caller_saved)
        )));
    }
    let mut safe_assignments = Vec::new();
    for slot in &callee_saved {
        let mut regs = caller_saved.clone();
        regs.push(slot.clone());
        for perm in permutations_of3(&regs) {
            safe_assignments.push(Assignment {
                role_map: RoleMap {
                    i: perm[0].clone(),
                    h: perm[1].clone(),
                    r: perm[2].clone(),
                },
                save_slot: slot.clone(),
            });
        }
    }
    let original_map = RoleMap {
        i: "r10".into(),
        h: "r11".into(),
        r: "rbx".into(),
    };
    if !safe_assignments
        .iter()
        .any(|a| a.role_map == original_map && a.save_slot == ORIGINAL_SAVE_SLOT)
    {
        return Err(WError::Runtime(
            "original assignment not in decoded safe assignment set".to_string(),
        ));
    }
    let fixed_registers: Vec<String> = fixed.into_iter().collect();
    let alias_map: Vec<(String, String)> = allocatable
        .iter()
        .map(|r| (r.clone(), alias32(r).unwrap_or("").to_string()))
        .collect();
    let mut sorted_slots: Vec<String> = slots_set.into_iter().collect();
    sorted_slots.sort();
    Ok(PoolInfo {
        fixed_abi_bindings: source_fixed,
        fixed_registers,
        allocatable_pool: allocatable,
        caller_saved_pool: caller_saved,
        callee_saved_pool: callee_saved,
        existing_save_slots: sorted_slots,
        save_slot_capacity: capacity,
        alias32: alias_map,
        safe_assignments,
    })
}

pub fn prior_exhaustive_role_maps() -> Vec<RoleMap> {
    permutations_of3(&["r10", "r11", "rbx"])
        .into_iter()
        .map(|p| RoleMap {
            i: p[0].to_string(),
            h: p[1].to_string(),
            r: p[2].to_string(),
        })
        .collect()
}

pub fn fresh_register_assignments(pool: &PoolInfo) -> Vec<Assignment> {
    let excluded: Vec<RoleMap> = prior_exhaustive_role_maps();
    pool.safe_assignments
        .iter()
        .filter(|item| !excluded.contains(&item.role_map))
        .cloned()
        .collect()
}

fn value_for_define(name: &str, assignment: &RoleMap) -> WResult<String> {
    match name {
        "i" | "h" | "r" => Ok(assignment.get(name).unwrap_or("").to_string()),
        "hshort" => alias32(&assignment.h).map(|s| s.to_string()),
        "ishort" => alias32(&assignment.i).map(|s| s.to_string()),
        _ => Err(WError::Runtime(format!("unexpected mutable define {name}"))),
    }
}

pub struct RewriteResult {
    pub source: String,
    pub changed: Vec<J>,
}

pub fn rewrite_cmadd_register_source(
    text: &str,
    assignment: &RoleMap,
    save_slot: Option<&str>,
) -> WResult<RewriteResult> {
    let values = assignment.values();
    if values.iter().collect::<BTreeSet<_>>().len() != 3 {
        return Err(WError::Runtime(
            "assignment must use three distinct registers".to_string(),
        ));
    }
    for reg in &values {
        if FIXED_ABI.iter().any(|(_, v)| v == reg)
            || FIXED_ABI_AND_BODY_REGS.contains(&reg.as_str())
        {
            return Err(WError::Runtime(format!(
                "assignment touches fixed ABI/body register {reg}"
            )));
        }
        if !X86_GPR64.contains(&reg.as_str()) {
            return Err(WError::Runtime(format!(
                "unknown register {reg} in assignment"
            )));
        }
    }
    let callee_used: Vec<String> = values
        .iter()
        .filter(|r| CALLEE_SAVED.contains(&r.as_str()))
        .cloned()
        .collect();
    if callee_used.len() != 1 {
        return Err(WError::Runtime(format!(
            "a single-save-slot assignment must use exactly one callee-saved register, got {}",
            py_list_str(&callee_used)
        )));
    }
    let save_slot = save_slot.unwrap_or(&callee_used[0]).to_string();
    if save_slot != callee_used[0] {
        return Err(WError::Runtime(format!(
            "save slot {save_slot} does not match the callee-saved role register {}",
            callee_used[0]
        )));
    }
    let original = RoleMap {
        i: "r10".into(),
        h: "r11".into(),
        r: "rbx".into(),
    };
    if *assignment == original {
        return Err(WError::Runtime(
            "identity register assignment is not a mutation".to_string(),
        ));
    }
    let define_re = crate::tools::measurement_regex::Regex::new(
        r"^(\s*#define\s+)([a-z][a-z0-9]*)(\s+)(\S+)(\s*)$",
    )
    .map_err(WError::Runtime)?;
    let push_re =
        crate::tools::measurement_regex::Regex::new(r"^(\s*CFI_PUSH\()([a-z][a-z0-9]*)(\)\s*)$")
            .map_err(WError::Runtime)?;
    let pop_re =
        crate::tools::measurement_regex::Regex::new(r"^(\s*CFI_POP\()([a-z][a-z0-9]*)(\)\s*)$")
            .map_err(WError::Runtime)?;
    let fixed_re =
        crate::tools::measurement_regex::Regex::new(r"^\s*#define\s+([a-z][a-z0-9]*)\s+(\S+)\s*$")
            .map_err(WError::Runtime)?;
    let lines: Vec<&str> = gov_util::splitlines_keepends_py(text);
    let mut new_lines: Vec<String> = lines.iter().map(|l| (*l).to_string()).collect();
    let mut seen_defines: BTreeMap<String, i64> = BTreeMap::new();
    let mut seen_push = 0i64;
    let mut seen_pop = 0i64;
    let mut changed: Vec<J> = Vec::new();
    let mut changed_indices: BTreeSet<usize> = BTreeSet::new();
    for (i, line) in lines.iter().enumerate() {
        let body_end = line.trim_end_matches(|c| c == '\r' || c == '\n').len();
        let body = &line[..body_end];
        let ending = &line[body_end..];
        if let Some(m) = define_re.full_match(body) {
            let name = m.group(body, 2).unwrap_or("");
            if MUTABLE_DEFINE_NAMES.contains(&name) {
                let prefix = m.group(body, 1).unwrap_or("");
                let sep = m.group(body, 3).unwrap_or("");
                let old_value = m.group(body, 4).unwrap_or("");
                let suffix = m.group(body, 5).unwrap_or("");
                let new_value = value_for_define(name, assignment)?;
                *seen_defines.entry(name.to_string()).or_insert(0) += 1;
                let new_line = format!("{prefix}{name}{sep}{new_value}{suffix}{ending}");
                new_lines[i] = new_line.clone();
                changed_indices.insert(i);
                if new_line != *line {
                    changed.push(J::obj(vec![
                        ("line".to_string(), J::int((i + 1) as i64)),
                        ("field".to_string(), J::str(format!("define:{name}"))),
                        ("old".to_string(), J::str(old_value)),
                        ("new".to_string(), J::str(new_value)),
                        ("text".to_string(), J::str(new_line.trim_end_matches('\n'))),
                    ]));
                }
            }
        }
        if let Some(m) = push_re.full_match(body) {
            let old_slot = m.group(body, 2).unwrap_or("");
            if old_slot != ORIGINAL_SAVE_SLOT {
                continue;
            }
            seen_push += 1;
            let prefix = m.group(body, 1).unwrap_or("");
            let suffix = m.group(body, 3).unwrap_or("");
            let new_line = format!("{prefix}{save_slot}{suffix}{ending}");
            new_lines[i] = new_line.clone();
            changed_indices.insert(i);
            if new_line != *line {
                changed.push(J::obj(vec![
                    ("line".to_string(), J::int((i + 1) as i64)),
                    ("field".to_string(), J::str("CFI_PUSH")),
                    ("old".to_string(), J::str(old_slot)),
                    ("new".to_string(), J::str(&save_slot)),
                    ("text".to_string(), J::str(new_line.trim_end_matches('\n'))),
                ]));
            }
        }
        if let Some(m) = pop_re.full_match(body) {
            let old_slot = m.group(body, 2).unwrap_or("");
            if old_slot != ORIGINAL_SAVE_SLOT {
                continue;
            }
            seen_pop += 1;
            let prefix = m.group(body, 1).unwrap_or("");
            let suffix = m.group(body, 3).unwrap_or("");
            let new_line = format!("{prefix}{save_slot}{suffix}{ending}");
            new_lines[i] = new_line.clone();
            changed_indices.insert(i);
            if new_line != *line {
                changed.push(J::obj(vec![
                    ("line".to_string(), J::int((i + 1) as i64)),
                    ("field".to_string(), J::str("CFI_POP")),
                    ("old".to_string(), J::str(old_slot)),
                    ("new".to_string(), J::str(&save_slot)),
                    ("text".to_string(), J::str(new_line.trim_end_matches('\n'))),
                ]));
            }
        }
    }
    for name in MUTABLE_DEFINE_NAMES {
        if seen_defines.get(name).copied().unwrap_or(0) != 1 {
            return Err(WError::Runtime(format!(
                "expected one define line for {name}, seen {}",
                seen_defines.get(name).copied().unwrap_or(0)
            )));
        }
    }
    if seen_push != 1 || seen_pop != 1 {
        return Err(WError::Runtime(
            "expected exactly one CFI_PUSH/CFI_POP save-slot line".to_string(),
        ));
    }
    let field_of = |entry: &J| -> String {
        entry
            .get("field")
            .and_then(J::as_str)
            .unwrap_or("")
            .to_string()
    };
    let push_changes = changed.iter().filter(|c| field_of(c) == "CFI_PUSH").count();
    let pop_changes = changed.iter().filter(|c| field_of(c) == "CFI_POP").count();
    if save_slot != ORIGINAL_SAVE_SLOT {
        if push_changes != 1 || pop_changes != 1 {
            return Err(WError::Runtime(
                "expected exactly one push and one pop slot rewrite".to_string(),
            ));
        }
    } else if push_changes != 0 || pop_changes != 0 {
        return Err(WError::Runtime(
            "rebound slot changed no push/pop lines".to_string(),
        ));
    }
    if changed.is_empty() {
        return Err(WError::Runtime(
            "register rewrite changed no lines".to_string(),
        ));
    }
    let mut fixed_seen: BTreeMap<String, String> = BTreeMap::new();
    for (i, line) in lines.iter().enumerate() {
        let body = line.trim_end_matches(|c| c == '\r' || c == '\n');
        if let Some(m) = fixed_re.match_anchored(body) {
            let name = m.group(body, 1).unwrap_or("");
            if FIXED_ROLES.contains(&name) {
                fixed_seen.insert(name.to_string(), m.group(body, 2).unwrap_or("").to_string());
                if new_lines[i] != *line {
                    return Err(WError::Runtime(format!(
                        "fixed role define line {} changed",
                        i + 1
                    )));
                }
            }
        }
    }
    let expected_map: BTreeMap<&str, &str> = FIXED_ABI.iter().copied().collect();
    let matches_abi = fixed_seen.len() == expected_map.len()
        && expected_map
            .iter()
            .all(|(k, v)| fixed_seen.get(*k).map(|s| s.as_str()) == Some(*v));
    if !matches_abi {
        let rendered = format!(
            "{{{}}}",
            fixed_seen
                .iter()
                .map(|(k, v)| format!("{}: {}", gov_util::py_repr(k), gov_util::py_repr(v)))
                .collect::<Vec<_>>()
                .join(", ")
        );
        return Err(WError::Runtime(format!(
            "fixed role defines differ from expected ABI: {rendered}"
        )));
    }
    for (i, line) in lines.iter().enumerate() {
        if !changed_indices.contains(&i) && new_lines[i] != *line {
            return Err(WError::Runtime(format!(
                "unexpected change outside role/save lines at line {}",
                i + 1
            )));
        }
    }
    Ok(RewriteResult {
        source: new_lines.concat(),
        changed,
    })
}

pub struct Spec {
    pub source: String,
    pub meta: J,
}

pub fn register_permutation_specs(
    original_text: &str,
    seed: i64,
    pool: &PoolInfo,
) -> WResult<Vec<Spec>> {
    let mut fresh = fresh_register_assignments(pool);
    am::PyRandom::new(seed).shuffle(&mut fresh);
    let mut out = Vec::new();
    for (candidate_index, item) in fresh.iter().enumerate() {
        let rewritten =
            rewrite_cmadd_register_source(original_text, &item.role_map, Some(&item.save_slot))?;
        let tofile = format!(
            "bignum_cmadd_reg_{}_{}_{}.S",
            item.role_map.i, item.role_map.h, item.role_map.r
        );
        let diff =
            py_diff::unified_diff(original_text, &rewritten.source, "bignum_cmadd.S", &tofile);
        let alias_h = alias32(&item.role_map.h)?.to_string();
        let alias_i = alias32(&item.role_map.i)?.to_string();
        let meta = J::obj(vec![
            ("operator".to_string(), J::str("register_permutation")),
            (
                "candidate_index".to_string(),
                J::int(candidate_index as i64),
            ),
            ("role_map".to_string(), item.role_map.to_json()),
            ("save_slot".to_string(), J::str(&item.save_slot)),
            ("callee_saved_used".to_string(), J::str(&item.save_slot)),
            (
                "fixed_abi".to_string(),
                J::obj(
                    FIXED_ABI
                        .iter()
                        .map(|(k, v)| ((*k).to_string(), J::str(*v)))
                        .collect::<Vec<_>>(),
                ),
            ),
            (
                "alias_map".to_string(),
                J::obj(vec![
                    ("hshort".to_string(), J::str(alias_h)),
                    ("ishort".to_string(), J::str(alias_i)),
                ]),
            ),
            (
                "changed_lines".to_string(),
                J::Arr(rewritten.changed.clone()),
            ),
            (
                "changed_line_count".to_string(),
                J::int(rewritten.changed.len() as i64),
            ),
            ("source_diff".to_string(), J::str(diff)),
        ]);
        out.push(Spec {
            source: rewritten.source,
            meta,
        });
    }
    Ok(out)
}

// ---------------------------------------------------------------------------
// Widened instruction substitutions with CFG liveness
// ---------------------------------------------------------------------------

fn canon_reg(operand: &str) -> (Option<String>, Option<String>) {
    let tok = operand.trim().to_lowercase();
    let alias = match tok.as_str() {
        "eax" | "ax" | "al" | "ah" => Some("rax"),
        "ebx" | "bx" | "bl" | "bh" => Some("rbx"),
        "ecx" | "cx" | "cl" | "ch" => Some("rcx"),
        "edx" | "dx" | "dl" | "dh" => Some("rdx"),
        "esi" | "si" | "sil" => Some("rsi"),
        "edi" | "di" | "dil" => Some("rdi"),
        "ebp" | "bp" | "bpl" => Some("rbp"),
        "esp" | "sp" | "spl" => Some("rsp"),
        "r8d" | "r8w" | "r8b" => Some("r8"),
        "r9d" | "r9w" | "r9b" => Some("r9"),
        "r10d" | "r10w" | "r10b" => Some("r10"),
        "r11d" | "r11w" | "r11b" => Some("r11"),
        "r12d" | "r12w" | "r12b" => Some("r12"),
        "r13d" | "r13w" | "r13b" => Some("r13"),
        "r14d" | "r14w" | "r14b" => Some("r14"),
        "r15d" | "r15w" | "r15b" => Some("r15"),
        _ => None,
    };
    if let Some(canon) = alias {
        return (Some(canon.to_string()), Some(tok));
    }
    if am::REGS64.contains(&tok.as_str()) {
        return (Some(tok.clone()), Some(tok));
    }
    (None, None)
}

fn is_zero_literal(text: &str) -> bool {
    matches!(text.trim().to_lowercase().as_str(), "0" | "0x0")
}

fn leading_indent(text: &str) -> String {
    let trimmed = text.trim_start();
    text[..text.len() - trimmed.len()].to_string()
}

fn flags_sorted() -> Vec<String> {
    ALL_FLAGS.iter().map(|s| (*s).to_string()).collect()
}

fn non_cf_flags_sorted() -> Vec<String> {
    ALL_FLAGS
        .iter()
        .filter(|f| **f != "CF")
        .map(|s| (*s).to_string())
        .collect()
}

#[derive(Clone)]
pub struct Candidate {
    pub id: String,
    pub form: String,
    pub kind: String,
    pub index: usize,
    pub original: String,
    pub replacement: Vec<String>,
    pub required_dead_flags: Vec<String>,
    pub clobbered_regs: Vec<String>,
    pub equivalence: String,
    pub extra: Vec<(String, J)>,
    pub sound: Option<bool>,
    pub soundness_reason: Option<String>,
}

impl Candidate {
    fn to_json(&self, include_sound: bool) -> J {
        let mut members: Vec<(String, J)> = vec![
            ("id".to_string(), J::str(&self.id)),
            ("form".to_string(), J::str(&self.form)),
            ("kind".to_string(), J::str(&self.kind)),
            ("index".to_string(), J::int(self.index as i64)),
            ("original".to_string(), J::str(&self.original)),
            (
                "replacement".to_string(),
                J::Arr(self.replacement.iter().map(|s| J::str(s)).collect()),
            ),
            (
                "required_dead_flags".to_string(),
                J::Arr(self.required_dead_flags.iter().map(|s| J::str(s)).collect()),
            ),
            (
                "clobbered_regs".to_string(),
                J::Arr(self.clobbered_regs.iter().map(|s| J::str(s)).collect()),
            ),
            ("equivalence".to_string(), J::str(&self.equivalence)),
        ];
        for (k, v) in &self.extra {
            members.push((k.clone(), v.clone()));
        }
        if include_sound {
            members.push(("sound".to_string(), J::bool(self.sound.unwrap_or(false))));
            members.push((
                "soundness_reason".to_string(),
                J::str(self.soundness_reason.clone().unwrap_or_default()),
            ));
        }
        J::Obj(members)
    }
}

fn raw_substitution_candidates(items: &[Instruction]) -> WResult<Vec<Candidate>> {
    let mut candidates = Vec::new();
    let mut add = |form: &str,
                   kind: &str,
                   index: usize,
                   it: &Instruction,
                   replacement: Vec<String>,
                   required: Vec<String>,
                   clobbered: Vec<String>,
                   equivalence: &str,
                   extra: Vec<(String, J)>| {
        candidates.push(Candidate {
            id: format!("{kind}:{index}"),
            form: form.to_string(),
            kind: kind.to_string(),
            index,
            original: it.text.trim().to_string(),
            replacement: replacement
                .into_iter()
                .map(|line| line.trim_end().to_string())
                .collect(),
            required_dead_flags: required,
            clobbered_regs: clobbered,
            equivalence: equivalence.to_string(),
            extra,
            sound: None,
            soundness_reason: None,
        });
    };
    for (index, it) in items.iter().enumerate() {
        if !it.instr || it.control {
            continue;
        }
        let mnem = it.mnem.as_str();
        let ops = &it.operands;
        let indent = leading_indent(&it.text);
        if mnem == "xor" && ops.len() == 2 {
            let (r0, _) = canon_reg(&ops[0]);
            let (r1, _) = canon_reg(&ops[1]);
            if let (Some(r0), Some(r1)) = (r0, r1) {
                if r0 == r1 && r0 != "rsp" {
                    let reg = r0.clone();
                    let alias = alias32(&reg)?;
                    add(
                        "zeroing_idiom",
                        "xor_to_mov64",
                        index,
                        it,
                        vec![format!("{indent}mov {reg}, 0")],
                        flags_sorted(),
                        Vec::new(),
                        "xor r,r zeroes r; replacement zeroes r and touches no flags, so the flags the original clears must be dead",
                        vec![("reg".into(), J::str(&reg))],
                    );
                    add(
                        "zeroing_idiom",
                        "xor_to_mov32",
                        index,
                        it,
                        vec![format!("{indent}mov {alias}, 0")],
                        flags_sorted(),
                        Vec::new(),
                        "mov r32,0 zero-extends to r=0 on x86-64 and touches no flags; the flags the original clears must be dead",
                        vec![
                            ("reg".into(), J::str(&reg)),
                            ("alias32".into(), J::str(alias)),
                        ],
                    );
                    add(
                        "zeroing_idiom",
                        "xor_to_sub",
                        index,
                        it,
                        vec![format!("{indent}sub {reg}, {reg}")],
                        flags_sorted(),
                        Vec::new(),
                        "sub r,r zeroes r and writes flags; the original xor also writes flags, so all flags that differ must be dead",
                        vec![("reg".into(), J::str(&reg))],
                    );
                    add(
                        "zeroing_idiom",
                        "xor_to_and0",
                        index,
                        it,
                        vec![format!("{indent}and {reg}, 0")],
                        flags_sorted(),
                        Vec::new(),
                        "and r,0 zeroes r and writes flags; all differing flags must be dead",
                        vec![("reg".into(), J::str(&reg))],
                    );
                }
            }
        }
        if (mnem == "mov" || mnem == "movq") && ops.len() == 2 {
            let (dst, dst_tok) = canon_reg(&ops[0]);
            if let (Some(dst), Some(dst_tok)) = (dst, dst_tok) {
                if is_zero_literal(&ops[1]) && dst != "rsp" {
                    if dst_tok != dst {
                        add(
                            "zeroing_idiom",
                            "mov32_zero_to_mov64",
                            index,
                            it,
                            vec![format!("{indent}mov {dst}, 0")],
                            Vec::new(),
                            Vec::new(),
                            "mov r32,0 and mov r64,0 both set the full 64-bit register to zero and touch no flags",
                            vec![
                                ("reg".into(), J::str(&dst)),
                                ("alias32".into(), J::str(&dst_tok)),
                            ],
                        );
                        add(
                            "zeroing_idiom",
                            "mov32_zero_to_xor",
                            index,
                            it,
                            vec![format!("{indent}xor {dst}, {dst}")],
                            flags_sorted(),
                            Vec::new(),
                            "xor r,r zeroes r but writes flags; the original mov wrote none, so every flag must be dead",
                            vec![
                                ("reg".into(), J::str(&dst)),
                                ("alias32".into(), J::str(&dst_tok)),
                            ],
                        );
                    } else {
                        add(
                            "zeroing_idiom",
                            "mov64_zero_to_xor",
                            index,
                            it,
                            vec![format!("{indent}xor {dst}, {dst}")],
                            flags_sorted(),
                            Vec::new(),
                            "xor r,r zeroes r but writes flags; the original mov wrote none, so every flag must be dead",
                            vec![("reg".into(), J::str(&dst))],
                        );
                    }
                }
            }
        }
        if (mnem == "inc" || mnem == "dec") && ops.len() == 1 {
            let (reg, _) = canon_reg(&ops[0]);
            if let Some(reg) = reg {
                if reg != "rsp" {
                    let delta = if mnem == "inc" { "+1" } else { "-1" };
                    add(
                        "lea_add_arithmetic",
                        &format!("{mnem}_to_lea"),
                        index,
                        it,
                        vec![format!("{indent}lea {reg}, [{reg}{delta}]")],
                        non_cf_flags_sorted(),
                        Vec::new(),
                        &format!("{mnem} writes all flags except CF and preserves CF; lea writes no flags and preserves CF, so every non-CF flag must be dead"),
                        vec![
                            ("reg".into(), J::str(&reg)),
                            (
                                "delta".into(),
                                J::int(if mnem == "inc" { 1 } else { -1 }),
                            ),
                        ],
                    );
                }
            }
        }
        if (mnem == "add" || mnem == "addq") && ops.len() == 2 {
            let (d, _) = canon_reg(&ops[0]);
            let (s, _) = canon_reg(&ops[1]);
            if let (Some(d), Some(s)) = (d, s) {
                if d != "rsp" && s != "rsp" {
                    add(
                        "lea_add_arithmetic",
                        "add_to_lea",
                        index,
                        it,
                        vec![format!("{indent}lea {d}, [{d}+{s}]")],
                        flags_sorted(),
                        Vec::new(),
                        "lea d,[d+s] computes the same sum without flags; the add's flags must all be dead",
                        vec![
                            ("dest".into(), J::str(&d)),
                            ("src".into(), J::str(&s)),
                        ],
                    );
                }
            }
        }
        if (mnem == "sub" || mnem == "subq") && ops.len() == 2 {
            let (d, _) = canon_reg(&ops[0]);
            let (s, _) = canon_reg(&ops[1]);
            if let (Some(d), Some(s)) = (d, s) {
                if d != s && d != "rsp" && s != "rsp" {
                    add(
                        "sub_neg_add",
                        "sub_to_neg_add",
                        index,
                        it,
                        vec![
                            format!("{indent}neg {s}"),
                            format!("{indent}add {d}, {s}"),
                        ],
                        flags_sorted(),
                        vec![s.clone()],
                        "d := d + (-s) equals d - s modulo 2^64; s is overwritten, so s must be dead after the site, and all flags must be dead",
                        vec![
                            ("dest".into(), J::str(&d)),
                            ("src".into(), J::str(&s)),
                        ],
                    );
                }
            }
        }
        if mnem == "test" && ops.len() == 2 {
            let (r0, _) = canon_reg(&ops[0]);
            let (r1, _) = canon_reg(&ops[1]);
            if let (Some(r0), Some(r1)) = (r0, r1) {
                if r0 == r1 && r0 != "rsp" {
                    add(
                        "test_and",
                        "test_to_and",
                        index,
                        it,
                        vec![format!("{indent}and {r0}, {r0}")],
                        Vec::new(),
                        Vec::new(),
                        "and r,r writes the same value r and identical ZF/SF/PF/CF/OF as test r,r (AF undefined in both)",
                        vec![("reg".into(), J::str(&r0))],
                    );
                    add(
                        "test_and",
                        "test_to_or",
                        index,
                        it,
                        vec![format!("{indent}or {r0}, {r0}")],
                        Vec::new(),
                        Vec::new(),
                        "or r,r writes the same value r and identical ZF/SF/PF/CF/OF as test r,r (AF undefined in both)",
                        vec![("reg".into(), J::str(&r0))],
                    );
                }
            }
        }
    }
    Ok(candidates)
}

fn apply_substitution_candidate(items: &[Instruction], candidate: &Candidate) -> Vec<Instruction> {
    let mut out = Vec::new();
    for (i, it) in items.iter().enumerate() {
        if i == candidate.index {
            for line in &candidate.replacement {
                let mut new_item = am::analyze(line);
                new_item.site = Some(candidate.id.clone());
                out.push(new_item);
            }
        } else {
            out.push(it.clone());
        }
    }
    out
}

struct LivenessResult {
    live_out_r: BTreeMap<usize, BTreeSet<String>>,
    live_out_f: BTreeMap<usize, BTreeSet<String>>,
    unknown: bool,
}

fn effective_reads(it: &Instruction) -> BTreeSet<String> {
    let mut reads = it.reads.clone();
    let ops = &it.operands;
    if matches!(it.mnem.as_str(), "sub" | "subq" | "sbb" | "sbbq" | "xor") && ops.len() >= 2 {
        let (r0, _) = canon_reg(&ops[0]);
        let (r1, _) = canon_reg(&ops[1]);
        if let (Some(r0), Some(r1)) = (r0, r1) {
            if r0 == r1 {
                reads.remove(&r0);
            }
        }
    }
    reads
}

fn liveness(items: &[Instruction]) -> WResult<LivenessResult> {
    let instr_idx: Vec<usize> = items
        .iter()
        .enumerate()
        .filter(|(_, it)| it.instr)
        .map(|(i, _)| i)
        .collect();
    if instr_idx.is_empty() {
        return Err(WError::Runtime("no instructions to analyse".to_string()));
    }
    let mut label_target: BTreeMap<String, usize> = BTreeMap::new();
    for (pos, it) in items.iter().enumerate() {
        if it.instr {
            continue;
        }
        let text = it.text.trim();
        if text.ends_with(':') && !text.starts_with('.') {
            for j in (pos + 1)..items.len() {
                if items[j].instr {
                    label_target.insert(text[..text.len() - 1].to_string(), j);
                    break;
                }
            }
        }
    }
    let mut next_instr: BTreeMap<usize, Option<usize>> = BTreeMap::new();
    for (pos, i) in instr_idx.iter().enumerate() {
        next_instr.insert(*i, instr_idx.get(pos + 1).copied());
    }
    let mut successors: BTreeMap<usize, Vec<Option<usize>>> = BTreeMap::new();
    let mut unknown = false;
    for i in &instr_idx {
        let it = &items[*i];
        let mnem = it.mnem.as_str();
        let ops = &it.operands;
        if mnem == "ret" || mnem == "retq" {
            successors.insert(*i, Vec::new());
            continue;
        }
        if mnem == "call" || mnem == "callq" || mnem == "loop" || mnem.starts_with('j') {
            let mut target = None;
            if let Some(tok) = ops.last() {
                target = label_target.get(tok.trim()).copied();
                if target.is_none() {
                    unknown = true;
                }
            }
            if mnem == "jmp" || mnem == "jmpq" {
                successors.insert(
                    *i,
                    match target {
                        Some(t) => vec![Some(t)],
                        None => Vec::new(),
                    },
                );
            } else {
                let mut succ = Vec::new();
                if let Some(Some(next)) = next_instr.get(i) {
                    succ.push(Some(*next));
                }
                if let Some(t) = target {
                    succ.push(Some(t));
                }
                successors.insert(*i, succ);
            }
            if matches!(mnem, "call" | "callq" | "loop") {
                unknown = true;
            }
            continue;
        }
        if it.control {
            unknown = true;
        }
        let mut succ = Vec::new();
        if let Some(Some(next)) = next_instr.get(i) {
            succ.push(Some(*next));
        }
        successors.insert(*i, succ);
    }
    let mut live_in_r: BTreeMap<usize, BTreeSet<String>> =
        instr_idx.iter().map(|i| (*i, BTreeSet::new())).collect();
    let mut live_in_f: BTreeMap<usize, BTreeSet<String>> =
        instr_idx.iter().map(|i| (*i, BTreeSet::new())).collect();
    let mut live_out_r: BTreeMap<usize, BTreeSet<String>> =
        instr_idx.iter().map(|i| (*i, BTreeSet::new())).collect();
    let mut live_out_f: BTreeMap<usize, BTreeSet<String>> =
        instr_idx.iter().map(|i| (*i, BTreeSet::new())).collect();
    let all_regs: BTreeSet<String> = am::REGS64.iter().map(|s| (*s).to_string()).collect();
    let flags: BTreeSet<String> = ALL_FLAGS.iter().map(|s| (*s).to_string()).collect();
    let mut changed = true;
    while changed {
        changed = false;
        for i in instr_idx.iter().rev() {
            let it = &items[*i];
            let mut out_r: BTreeSet<String> = BTreeSet::new();
            let mut out_f: BTreeSet<String> = BTreeSet::new();
            for s in successors.get(i).cloned().unwrap_or_default() {
                match s {
                    None => {
                        unknown = true;
                        out_r.extend(all_regs.iter().cloned());
                        out_f.extend(flags.iter().cloned());
                    }
                    Some(succ) => {
                        if let Some(v) = live_in_r.get(&succ) {
                            out_r.extend(v.iter().cloned());
                        }
                        if let Some(v) = live_in_f.get(&succ) {
                            out_f.extend(v.iter().cloned());
                        }
                    }
                }
            }
            if unknown {
                out_r.extend(all_regs.iter().cloned());
                out_f.extend(flags.iter().cloned());
            }
            live_out_r.insert(*i, out_r.clone());
            live_out_f.insert(*i, out_f.clone());
            let mut in_r = effective_reads(it);
            for reg in out_r {
                if !it.writes.contains(&reg) {
                    in_r.insert(reg);
                }
            }
            let mut in_f = it.reads_flags.clone();
            for flag in out_f {
                if !it.writes_flags.contains(&flag) {
                    in_f.insert(flag);
                }
            }
            if in_r != *live_in_r.get(i).unwrap() || in_f != *live_in_f.get(i).unwrap() {
                live_in_r.insert(*i, in_r);
                live_in_f.insert(*i, in_f);
                changed = true;
            }
        }
    }
    Ok(LivenessResult {
        live_out_r,
        live_out_f,
        unknown,
    })
}

pub fn verify_substitution_candidate(
    items: &[Instruction],
    candidate: &Candidate,
) -> WResult<(bool, String)> {
    let mutated = apply_substitution_candidate(items, candidate);
    let live = liveness(&mutated)?;
    if live.unknown {
        return Ok((false, "liveness-unknown-instruction-or-target".to_string()));
    }
    let tagged: Vec<usize> = mutated
        .iter()
        .enumerate()
        .filter(|(_, it)| it.site.as_deref() == Some(candidate.id.as_str()))
        .map(|(i, _)| i)
        .collect();
    if tagged.is_empty() {
        return Ok((false, "replacement-not-found".to_string()));
    }
    let last_index = *tagged.last().unwrap();
    let required: BTreeSet<String> = candidate.required_dead_flags.iter().cloned().collect();
    let live_flags: Vec<String> = live
        .live_out_f
        .get(&last_index)
        .map(|s| {
            required
                .iter()
                .filter(|f| s.contains(*f))
                .cloned()
                .collect()
        })
        .unwrap_or_default();
    if !live_flags.is_empty() {
        return Ok((false, format!("live-flags:{}", live_flags.join(","))));
    }
    let clobbered: BTreeSet<String> = candidate.clobbered_regs.iter().cloned().collect();
    let live_regs: Vec<String> = live
        .live_out_r
        .get(&last_index)
        .map(|s| {
            clobbered
                .iter()
                .filter(|r| s.contains(*r))
                .cloned()
                .collect()
        })
        .unwrap_or_default();
    if !live_regs.is_empty() {
        return Ok((
            false,
            format!("clobbered-register-live:{}", live_regs.join(",")),
        ));
    }
    Ok((true, "sound".to_string()))
}

pub struct Catalogue {
    pub items: Vec<Instruction>,
    pub raw: Vec<Candidate>,
    pub sound: Vec<Candidate>,
    pub refused: Vec<Candidate>,
    pub forms: J,
    pub stage_reasons: J,
}

pub fn substitution_catalogue(plain_text: &str) -> WResult<Catalogue> {
    let items = am::parse(plain_text);
    let raw = raw_substitution_candidates(&items)?;
    let mut sound = Vec::new();
    let mut refused = Vec::new();
    for cand in &raw {
        let (ok, reason) = verify_substitution_candidate(&items, cand)?;
        let mut entry = cand.clone();
        entry.sound = Some(ok);
        entry.soundness_reason = Some(reason);
        if ok {
            sound.push(entry);
        } else {
            refused.push(entry);
        }
    }
    let mut forms_order: Vec<String> = Vec::new();
    let mut forms_data: BTreeMap<String, (i64, i64, i64, Vec<(String, i64)>)> = BTreeMap::new();
    for cand in &raw {
        if !forms_order.contains(&cand.form) {
            forms_order.push(cand.form.clone());
        }
        let entry = forms_data
            .entry(cand.form.clone())
            .or_insert((0, 0, 0, Vec::new()));
        entry.0 += 1;
    }
    for cand in &sound {
        if let Some(entry) = forms_data.get_mut(&cand.form) {
            entry.1 += 1;
        }
    }
    for cand in &refused {
        if let Some(entry) = forms_data.get_mut(&cand.form) {
            entry.2 += 1;
            let reason = cand.soundness_reason.clone().unwrap_or_default();
            if let Some((_, count)) = entry.3.iter_mut().find(|(k, _)| *k == reason) {
                *count += 1;
            } else {
                entry.3.push((reason, 1));
            }
        }
    }
    let forms = J::obj(
        forms_order
            .iter()
            .map(|name| {
                let (candidates, sound_n, refused_n, reasons) =
                    forms_data.get(name).cloned().unwrap_or_default();
                (
                    name.clone(),
                    J::obj(vec![
                        ("candidates".to_string(), J::int(candidates)),
                        ("sound".to_string(), J::int(sound_n)),
                        ("refused".to_string(), J::int(refused_n)),
                        (
                            "refusal_reasons".to_string(),
                            J::obj(
                                reasons
                                    .into_iter()
                                    .map(|(k, v)| (k, J::int(v)))
                                    .collect::<Vec<_>>(),
                            ),
                        ),
                    ]),
                )
            })
            .collect::<Vec<_>>(),
    );
    let stage_reasons = J::obj(vec![
        (
            "zeroing_idiom",
            J::str("xor/mov zeroing including 32-bit aliases, sub, and and-zero"),
        ),
        (
            "lea_add_arithmetic",
            J::str("inc/dec/add -> lea address arithmetic; memory-destination add has no lea equivalent and is inapplicable"),
        ),
        (
            "sub_neg_add",
            J::str("sub -> neg + add with source-register liveness"),
        ),
        (
            "test_and",
            J::str("test r,r -> and/or r,r exact flag equivalence"),
        ),
    ]);
    Ok(Catalogue {
        items,
        raw,
        sound,
        refused,
        forms,
        stage_reasons,
    })
}

pub fn instruction_substitution_specs(plain_text: &str, seed: i64) -> WResult<Vec<Spec>> {
    let catalogue = substitution_catalogue(plain_text)?;
    let items = &catalogue.items;
    let mut by_site: BTreeMap<usize, Vec<Candidate>> = BTreeMap::new();
    for cand in &catalogue.sound {
        by_site.entry(cand.index).or_default().push(cand.clone());
    }
    let mut site_indices: Vec<usize> = by_site.keys().copied().collect();
    let mut rng = am::PyRandom::new(seed);
    rng.shuffle(&mut site_indices);
    let mut primaries: Vec<Candidate> = Vec::new();
    let mut fallbacks: Vec<Candidate> = Vec::new();
    for site in site_indices {
        let mut alternatives = by_site.get(&site).cloned().unwrap_or_default();
        rng.shuffle(&mut alternatives);
        let mut chosen: Option<Candidate> = None;
        let mut rest: Vec<Candidate> = Vec::new();
        for cand in alternatives {
            if chosen.is_none() && cand.kind != "xor_to_mov64" {
                chosen = Some(cand);
            } else {
                rest.push(cand);
            }
        }
        if chosen.is_none() {
            chosen = Some(rest.remove(0));
        }
        primaries.push(chosen.unwrap());
        fallbacks.extend(rest);
    }
    let mut ordered = primaries;
    ordered.extend(fallbacks);
    let mut out = Vec::new();
    for (candidate_index, cand) in ordered.iter().enumerate() {
        let mutated = apply_substitution_candidate(items, cand);
        let source = format!(
            "{}\n",
            mutated
                .iter()
                .map(|it| it.text.as_str())
                .collect::<Vec<_>>()
                .join("\n")
        );
        let tofile = format!("bignum_cmadd_subst_{}_{}.S", cand.kind, cand.index);
        let diff = py_diff::unified_diff(plain_text, &source, "bignum_cmadd.clean.S", &tofile);
        let mut members: Vec<(String, J)> = vec![
            ("operator".into(), J::str("instruction_substitution")),
            ("candidate_index".into(), J::int(candidate_index as i64)),
            ("form".into(), J::str(&cand.form)),
            ("kind".into(), J::str(&cand.kind)),
            ("index".into(), J::int(cand.index as i64)),
            ("original".into(), J::str(&cand.original)),
            (
                "replacement".into(),
                J::Arr(cand.replacement.iter().map(|s| J::str(s)).collect()),
            ),
            (
                "required_dead_flags".into(),
                J::Arr(cand.required_dead_flags.iter().map(|s| J::str(s)).collect()),
            ),
            (
                "clobbered_regs".into(),
                J::Arr(cand.clobbered_regs.iter().map(|s| J::str(s)).collect()),
            ),
            ("equivalence".into(), J::str(&cand.equivalence)),
            (
                "soundness_reason".into(),
                J::str(cand.soundness_reason.clone().unwrap_or_default()),
            ),
            ("source_diff".into(), J::str(diff)),
        ];
        for key in ["reg", "alias32", "dest", "src", "delta"] {
            if let Some((_, value)) = cand.extra.iter().find(|(k, _)| k == key) {
                members.push((key.to_string(), value.clone()));
            }
        }
        out.push(Spec {
            source,
            meta: J::obj(members),
        });
    }
    Ok(out)
}

// ---------------------------------------------------------------------------
// Control-flow signatures and preprocessing
// ---------------------------------------------------------------------------

pub fn source_control_signature(items: &[Instruction]) -> J {
    let mut labels = Vec::new();
    let mut control = Vec::new();
    for item in items {
        let text = item.text.trim();
        if !item.instr && text.ends_with(':') && !text.starts_with('.') {
            labels.push(J::str(&text[..text.len() - 1]));
        }
        if item.instr && item.control {
            control.push(J::arr(vec![
                J::str(&item.mnem),
                J::arr(item.operands.iter().map(|s| J::str(s.clone())).collect()),
            ]));
        }
    }
    J::obj(vec![
        ("labels".to_string(), J::Arr(labels)),
        ("control".to_string(), J::Arr(control)),
    ])
}

pub fn object_control_signature(obj_path: &Path) -> WResult<J> {
    let output = Command::new(OBJDUMP)
        .arg("-d")
        .arg("--no-show-raw-insn")
        .arg(obj_path)
        .output()
        .map_err(|e| WError::Runtime(format!("objdump failed for {}: {e}", obj_path.display())))?;
    if !output.status.success() {
        return Err(WError::Runtime(format!(
            "objdump failed for {}: {}",
            obj_path.display(),
            String::from_utf8_lossy(&output.stderr)
        )));
    }
    let text = String::from_utf8_lossy(&output.stdout);
    let label_re = crate::tools::measurement_regex::Regex::new(r"^([0-9a-f]+) <([^>]+)>:$")
        .map_err(WError::Runtime)?;
    let insn_re =
        crate::tools::measurement_regex::Regex::new(r"^\s*([0-9a-f]+):\s+([A-Za-z0-9_.]+)\s*(.*)$")
            .map_err(WError::Runtime)?;
    let target_re =
        crate::tools::measurement_regex::Regex::new(r"<([^>]+)>").map_err(WError::Runtime)?;
    let mut labels = Vec::new();
    let mut edges = Vec::new();
    for line in text.lines() {
        let stripped = line.trim();
        if let Some(m) = label_re.match_anchored(stripped) {
            labels.push(J::str(m.group(stripped, 2).unwrap_or("")));
            continue;
        }
        if let Some(m) = insn_re.match_anchored(line) {
            let mnem = m.group(line, 2).unwrap_or("").to_lowercase();
            let rest = m.group(line, 3).unwrap_or("");
            if mnem.starts_with('j') || matches!(mnem.as_str(), "call" | "ret" | "retq" | "loop") {
                let target = target_re
                    .find(rest)
                    .and_then(|tm| tm.group(rest, 1))
                    .map(J::str)
                    .unwrap_or(J::Null);
                edges.push(J::arr(vec![J::str(mnem), target]));
            }
        }
    }
    Ok(J::obj(vec![
        ("labels".to_string(), J::Arr(labels)),
        ("edges".to_string(), J::Arr(edges)),
    ]))
}

pub fn preprocess_clean(include: &Path, src_path: &Path) -> WResult<String> {
    let output = Command::new(GCC)
        .arg("-E")
        .arg(format!("-I{}", include.display()))
        .arg(src_path)
        .output()
        .map_err(|e| WError::Runtime(format!("{e}")))?;
    if !output.status.success() {
        return Err(WError::Runtime(
            String::from_utf8_lossy(&output.stderr).into_owned(),
        ));
    }
    Ok(am::clean_preprocessed(&String::from_utf8_lossy(
        &output.stdout,
    )))
}

pub fn classify_refusal(stderr: &str) -> &'static str {
    let text = stderr.trim();
    if text.is_empty() {
        return "none";
    }
    let base = gv::classify_refusal(text);
    if base != "other-error" {
        return base;
    }
    let low = text.to_lowercase();
    if low.contains("cmadd-shape-refused") {
        return "cmadd-shape-refused";
    }
    if low.contains("refused:") {
        return "refused-other";
    }
    if low.contains("deferred-op") {
        return "deferred-op";
    }
    "other-error"
}

fn rendered_command(repo: &Path, cmd: &[String]) -> J {
    let mut out = Vec::new();
    for (index, arg) in cmd.iter().enumerate() {
        if index == 0 {
            out.push(J::str(
                resolve_path(Path::new(arg)).to_string_lossy().into_owned(),
            ));
        } else if Path::new(arg).exists() {
            out.push(J::str(rel(repo, Path::new(arg))));
        } else {
            out.push(J::str(arg.clone()));
        }
    }
    J::Arr(out)
}

fn run_emitter_cmadd(
    repo: &Path,
    emit: &Path,
    obj_path: &Path,
    query_path: &Path,
    out_path: &Path,
) -> (Vec<String>, i32, String, String) {
    let cmd = vec![
        emit.to_string_lossy().into_owned(),
        "--task".to_string(),
        TASK.to_string(),
        "--query".to_string(),
        query_path.to_string_lossy().into_owned(),
        "--object".to_string(),
        obj_path.to_string_lossy().into_owned(),
        "--mode".to_string(),
        "answer".to_string(),
        "--out".to_string(),
        out_path.to_string_lossy().into_owned(),
    ];
    match Command::new(&cmd[0])
        .args(&cmd[1..])
        .current_dir(repo)
        .output()
    {
        Ok(output) => (
            cmd,
            output.status.code().unwrap_or(-1),
            String::from_utf8_lossy(&output.stdout).into_owned(),
            String::from_utf8_lossy(&output.stderr).into_owned(),
        ),
        Err(error) => (cmd, -1, String::new(), format!("{error}")),
    }
}

fn insert_counter(counter: &mut Vec<(String, i64)>, key: &str) {
    if let Some((_, count)) = counter.iter_mut().find(|(k, _)| k == key) {
        *count += 1;
    } else {
        counter.push((key.to_string(), 1));
    }
}

fn counter_json(counter: &[(String, i64)]) -> J {
    J::obj(
        counter
            .iter()
            .map(|(k, v)| (k.clone(), J::int(*v)))
            .collect::<Vec<_>>(),
    )
}

fn py_counter_repr(counter: &[(String, i64)]) -> String {
    let parts: Vec<String> = counter
        .iter()
        .map(|(k, v)| format!("{}: {v}", gov_util::py_repr(k)))
        .collect();
    format!("{{{}}}", parts.join(", "))
}

pub struct Paths {
    pub repo: PathBuf,
    pub original_src: PathBuf,
    pub original_obj: PathBuf,
    pub include: PathBuf,
    pub frozen_query: PathBuf,
    pub emit: PathBuf,
    pub frozen_json: PathBuf,
    pub cargo_lock: PathBuf,
    pub default_out_root: PathBuf,
    pub default_manifest: PathBuf,
    pub out_root: PathBuf,
    pub manifest: PathBuf,
    pub bench: PathBuf,
    pub s2n_obj_dir: PathBuf,
    pub src_dir: PathBuf,
    pub obj_dir: PathBuf,
    pub ans_dir: PathBuf,
    pub log_dir: PathBuf,
    pub query_dir: PathBuf,
    pub pre_dir: PathBuf,
}

impl Paths {
    pub fn new(
        config: &WidenedConfig,
        repo: &Path,
        out_root: Option<&str>,
        manifest: Option<&str>,
    ) -> Self {
        let repo = resolve_path(repo);
        let default_out_root = repo.join(config.default_out_rel);
        let out_root = match out_root {
            Some(v) => abspath(&repo, v),
            None => default_out_root.clone(),
        };
        let default_manifest = repo.join(config.default_manifest_rel);
        let manifest = match manifest {
            Some(v) => abspath(&repo, v),
            None => default_manifest.clone(),
        };
        let mut paths = Paths {
            original_src: repo.join(EXPERIMENT_PATHS.0),
            original_obj: repo.join(EXPERIMENT_PATHS.1),
            include: repo.join(EXPERIMENT_PATHS.2),
            frozen_query: repo.join(DEFAULT_FROZEN_QUERY),
            emit: repo.join(DEFAULT_EMIT),
            frozen_json: repo.join(DEFAULT_FROZEN_JSON),
            cargo_lock: repo.join(DEFAULT_CARGO_LOCK),
            default_out_root: default_out_root.clone(),
            default_manifest,
            out_root: out_root.clone(),
            manifest,
            bench: out_root.clone(),
            s2n_obj_dir: repo.join(DEFAULT_S2N_OBJ_DIR),
            src_dir: out_root.join("src"),
            obj_dir: out_root.join("obj"),
            ans_dir: out_root.join("answer"),
            log_dir: out_root.join("logs"),
            query_dir: out_root.join("query"),
            pre_dir: out_root.join("pre"),
            repo,
        };
        if paths.out_root == PathBuf::new() {
            paths.out_root = default_out_root;
        }
        paths
    }
}

fn check_inputs(paths: &Paths) -> WResult<()> {
    need_file(&paths.original_src, "original cmadd source")?;
    need_file(&paths.original_obj, "original cmadd object")?;
    need_file(
        &paths.include.join("_internal_s2n_bignum_x86.h"),
        "include header",
    )?;
    need_file(&paths.frozen_query, "frozen cmadd query")?;
    need_file(&paths.frozen_json, "sealed frozen.json")?;
    need_file(&paths.cargo_lock, "Cargo.lock")?;
    need_tool(&paths.emit, "frozen emit_x86")?;
    for (tool, label) in [(GCC, "gcc"), (AS, "as"), (OBJDUMP, "objdump")] {
        need_tool(Path::new(tool), label)?;
    }
    Ok(())
}

fn ensure_dir(path: &Path) -> WResult<()> {
    fs::create_dir_all(path)?;
    Ok(())
}

fn clean_stale(paths: &Paths, tag: &str) -> WResult<()> {
    if let Ok(entries) = fs::read_dir(&paths.s2n_obj_dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
            let prefix = format!("bignum_cmadd_{tag}_");
            if name.starts_with(&prefix) && name.ends_with(".o") && path.is_file() {
                let _ = fs::remove_file(path);
            }
        }
    }
    let dirs: [(&Path, &str); 6] = [
        (&paths.src_dir, ".S"),
        (&paths.obj_dir, ".o"),
        (&paths.ans_dir, ".answer"),
        (&paths.log_dir, ""),
        (&paths.query_dir, ".query"),
        (&paths.pre_dir, ""),
    ];
    for (dir, suffix) in dirs {
        if let Ok(entries) = fs::read_dir(dir) {
            for entry in entries.flatten() {
                let path = entry.path();
                if !path.is_file() {
                    continue;
                }
                let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
                let matches = if suffix.is_empty() {
                    true
                } else {
                    name.ends_with(suffix)
                };
                if matches {
                    let _ = fs::remove_file(&path);
                }
            }
        }
    }
    Ok(())
}

struct OperatorResult {
    json: J,
    variants: Vec<J>,
    duplicates: Vec<J>,
}

fn duplicate_entry(
    cand_index: usize,
    obj_sha: &str,
    base_sha: &str,
    prior: &PriorDigests,
    meta: &J,
) -> J {
    let prior_sources: Vec<String> = prior
        .sources
        .get(obj_sha)
        .map(|set| set.iter().cloned().collect())
        .unwrap_or_default();
    let kind = if obj_sha == base_sha {
        "original"
    } else if !prior_sources.is_empty() {
        "prior-manifest"
    } else {
        "previously-selected-this-run"
    };
    J::obj(vec![
        ("candidate_index".to_string(), J::int(cand_index as i64)),
        ("object_sha256".to_string(), J::str(obj_sha)),
        ("kind".to_string(), J::str(kind)),
        (
            "prior_manifest_sources".to_string(),
            J::Arr(prior_sources.into_iter().map(J::str).collect()),
        ),
        ("meta".to_string(), meta.clone()),
    ])
}

#[allow(clippy::too_many_arguments)]
fn process_operator(
    config: &WidenedConfig,
    paths: &Paths,
    name: &str,
    description: &str,
    specs: &[Spec],
    target: Option<usize>,
    base_items: &[Instruction],
    base_obj_sig: &J,
    base_source_sig: &J,
    global_seen: &mut BTreeSet<String>,
    base_text_size: u64,
    base_ret: u64,
    prior: &PriorDigests,
) -> WResult<OperatorResult> {
    let mut variants: Vec<J> = Vec::new();
    let mut duplicates: Vec<J> = Vec::new();
    let mut assemble_failures: Vec<J> = Vec::new();
    let mut source_checks_failures: Vec<J> = Vec::new();
    let mut layout_failures: Vec<J> = Vec::new();
    let mut control_flow_failures: Vec<J> = Vec::new();
    let mut attempted = 0usize;
    let mut consumed = 0usize;
    let base_obj_sha = get_str(base_obj_sig, "sha256").unwrap_or("").to_string();
    let base_labels_targets = gv::labels_and_targets(base_items);

    for (cand_index, spec) in specs.iter().enumerate() {
        if let Some(limit) = target {
            if variants.len() >= limit {
                break;
            }
        }
        attempted += 1;
        consumed = cand_index + 1;
        let index = variants.len();
        let src_path = paths.src_dir.join(format!("{name}_{index:03}.S"));
        let obj_path = paths.obj_dir.join(format!("{name}_{index:03}.o"));
        fs::write(&src_path, spec.source.as_bytes())?;
        let meta = spec.meta.clone();

        let (ok, err) = gv::assemble(&src_path, &obj_path, &paths.include);
        if !ok {
            assemble_failures.push(J::obj(vec![
                ("candidate_index".to_string(), J::int(cand_index as i64)),
                ("error".to_string(), J::str(err.trim())),
                ("meta".to_string(), meta),
            ]));
            continue;
        }
        let obj_sha = sha256_file(&obj_path)?;
        if global_seen.contains(&obj_sha) {
            duplicates.push(duplicate_entry(
                cand_index,
                &obj_sha,
                &base_obj_sha,
                prior,
                &meta,
            ));
            continue;
        }

        let source_check = (|| -> WResult<J> {
            let clean_text = preprocess_clean(&paths.include, &src_path)?;
            let var_items = am::parse(&clean_text);
            Ok(source_control_signature(&var_items))
        })();
        let var_source_sig = match source_check {
            Ok(value) => value,
            Err(error) => {
                let message = match error {
                    WError::Die(m) | WError::Runtime(m) => m,
                };
                source_checks_failures.push(J::obj(vec![
                    ("candidate_index".to_string(), J::int(cand_index as i64)),
                    ("error".to_string(), J::str(message)),
                    ("meta".to_string(), meta.clone()),
                ]));
                continue;
            }
        };
        let clean_text_for_labels = preprocess_clean(&paths.include, &src_path);
        let var_items = match clean_text_for_labels {
            Ok(text) => am::parse(&text),
            Err(error) => {
                let message = match error {
                    WError::Die(m) | WError::Runtime(m) => m,
                };
                source_checks_failures.push(J::obj(vec![
                    ("candidate_index".to_string(), J::int(cand_index as i64)),
                    ("error".to_string(), J::str(message)),
                    ("meta".to_string(), meta.clone()),
                ]));
                continue;
            }
        };
        let (var_labels, var_targets) = gv::labels_and_targets(&var_items);
        let (base_labels, base_targets) = base_labels_targets.clone();
        if var_labels != base_labels
            || var_targets != base_targets
            || var_source_sig != *base_source_sig
        {
            source_checks_failures.push(J::obj(vec![
                ("candidate_index".to_string(), J::int(cand_index as i64)),
                (
                    "error".to_string(),
                    J::str("labels-targets-or-control-changed"),
                ),
                ("meta".to_string(), meta.clone()),
            ]));
            continue;
        }

        let layout = match decode_layout_exact(&obj_path, config.statement_adaptation) {
            Ok(value) => value,
            Err(error) => {
                let message = match error {
                    WError::Die(m) | WError::Runtime(m) => m,
                };
                layout_failures.push(J::obj(vec![
                    ("candidate_index".to_string(), J::int(cand_index as i64)),
                    ("error".to_string(), J::str(message)),
                    ("meta".to_string(), meta.clone()),
                ]));
                continue;
            }
        };

        let var_obj_sig = match object_control_signature(&obj_path) {
            Ok(value) => value,
            Err(error) => {
                let message = match error {
                    WError::Die(m) | WError::Runtime(m) => m,
                };
                control_flow_failures.push(J::obj(vec![
                    ("candidate_index".to_string(), J::int(cand_index as i64)),
                    ("error".to_string(), J::str(message)),
                    ("meta".to_string(), meta.clone()),
                ]));
                continue;
            }
        };
        if var_obj_sig.get("labels") != base_obj_sig.get("labels")
            || var_obj_sig.get("edges") != base_obj_sig.get("edges")
        {
            control_flow_failures.push(J::obj(vec![
                ("candidate_index".to_string(), J::int(cand_index as i64)),
                (
                    "error".to_string(),
                    J::str("object-labels-or-control-flow-changed"),
                ),
                ("meta".to_string(), meta.clone()),
            ]));
            continue;
        }

        global_seen.insert(obj_sha.clone());
        let staged_obj = paths.s2n_obj_dir.join(format!(
            "bignum_cmadd_{}_{}_{}_{:03}.o",
            config.tag, config.tag, name, index
        ));
        // Python: f"bignum_cmadd_{TAG}_{name}_{index:03d}.o"
        let staged_obj = paths.s2n_obj_dir.join(format!(
            "bignum_cmadd_{}_{}_{:03}.o",
            config.tag, name, index
        ));
        fs::write(&staged_obj, fs::read(&obj_path)?)?;
        let query_path = paths.query_dir.join(format!("{name}_{index:03}.query"));
        let frozen_text = fs::read_to_string(&paths.frozen_query)?;
        let mut maychange_added: Vec<String> = Vec::new();
        let mut maychange_add_list: Vec<String> = Vec::new();
        if config.statement_adaptation {
            if let J::Obj(meta_members) = &meta {
                let role_map = meta_members
                    .iter()
                    .find(|(k, _)| k == "role_map")
                    .map(|(_, v)| v.clone())
                    .unwrap_or(J::Null);
                let mut regs: Vec<String> = role_map
                    .as_obj()
                    .map(|m| m.iter().map(|(_, v)| v.py_str()).collect())
                    .unwrap_or_default();
                if let Some(slot) = meta_members
                    .iter()
                    .find(|(k, _)| k == "save_slot")
                    .and_then(|(_, v)| J::as_str(v))
                {
                    regs.push(slot.to_string());
                }
                for reg in regs {
                    let upper = reg.to_uppercase();
                    if !upper.is_empty() && !maychange_add_list.contains(&upper) {
                        maychange_add_list.push(upper);
                    }
                }
                maychange_add_list.sort();
            }
        }
        let gen_query_text = if config.statement_adaptation {
            generate_query_adapted(
                &frozen_text,
                layout.span,
                layout.exit_label,
                layout.entry_label,
                &maychange_add_list,
            )?
        } else {
            generate_query_plain(&frozen_text, layout.span, layout.exit_label)?
        };
        if config.statement_adaptation {
            let (_, entry_round, exit_round) = parse_query_layout(&gen_query_text)?;
            let (_, maychange_round) = parse_maychange_register_list(&gen_query_text)?;
            let (_, old_maychange) = parse_maychange_register_list(&frozen_text)?;
            maychange_added = maychange_round
                .iter()
                .filter(|r| !old_maychange.contains(r))
                .cloned()
                .collect();
            if entry_round != layout.entry_label || exit_round != layout.exit_label {
                return Err(WError::Runtime(
                    "generated query layout did not round-trip".to_string(),
                ));
            }
            if maychange_add_list
                .iter()
                .any(|r| !maychange_round.contains(r))
            {
                return Err(WError::Runtime(
                    "generated query MAYCHANGE omitted a mutated register".to_string(),
                ));
            }
        }
        fs::write(&query_path, gen_query_text.as_bytes())?;
        let answer_path = paths
            .ans_dir
            .join(format!("{name}_{index:03}.generated.answer"));
        let (cmd, rc, out, err) = run_emitter_cmadd(
            &paths.repo,
            &paths.emit,
            &staged_obj,
            &query_path,
            &answer_path,
        );
        let out_log = paths
            .log_dir
            .join(format!("{name}_{index:03}.generated.out"));
        let err_log = paths
            .log_dir
            .join(format!("{name}_{index:03}.generated.err"));
        fs::write(&out_log, out.as_bytes())?;
        fs::write(&err_log, err.as_bytes())?;
        let route_lines: Vec<J> = out
            .lines()
            .filter(|line| line.starts_with("ROUTE_REASON"))
            .map(|line| J::str(line.to_string()))
            .collect();
        let wrote = out
            .lines()
            .find(|line| line.starts_with("wrote "))
            .map(|line| J::str(line.to_string()))
            .unwrap_or(J::Null);
        let mut answer_sha = J::Null;
        let mut answer_bytes = J::Null;
        if rc == 0 && answer_path.is_file() {
            let data = fs::read(&answer_path)?;
            answer_sha = J::str(sha256_bytes(&data));
            answer_bytes = J::uint(data.len() as u64);
        } else if answer_path.exists() {
            let _ = fs::remove_file(&answer_path);
        }
        let refusal_class = if rc == 0 {
            J::Null
        } else {
            J::str(classify_refusal(&err))
        };
        let refusal_text = if rc == 0 { J::Null } else { J::str(err.trim()) };
        let object_bytes = fs::metadata(&staged_obj)?.len();

        let mut entry_members: Vec<(String, J)> = vec![
            ("operator".into(), J::str(name)),
            ("index".into(), J::int(index as i64)),
            ("candidate_index".into(), J::int(cand_index as i64)),
            ("attempt".into(), J::int((attempted - 1) as i64)),
            ("source".into(), J::str(rel(&paths.repo, &src_path))),
            ("source_sha256".into(), J::str(sha256_file(&src_path)?)),
            ("local_object".into(), J::str(rel(&paths.repo, &obj_path))),
            ("object".into(), J::str(rel(&paths.repo, &staged_obj))),
            ("object_sha256".into(), J::str(&obj_sha)),
            ("object_bytes".into(), J::int(object_bytes as i64)),
            (
                "text_size".into(),
                J::str(format!("0x{:x}", layout.text_size)),
            ),
            (
                "ret_full_offset".into(),
                J::str(format!("0x{:x}", layout.ret_full)),
            ),
            (
                "ret_stripped_offset".into(),
                J::str(format!("0x{:x}", layout.ret_stripped)),
            ),
            (
                "derived_code_span".into(),
                J::str(format!("0x{:x}", layout.span)),
            ),
        ];
        if config.statement_adaptation {
            entry_members.push((
                "derived_entry_label".into(),
                J::str(format!("0x{:x}", layout.entry_label)),
            ));
        }
        entry_members.extend(vec![
            (
                "derived_exit_label".into(),
                J::str(format!("0x{:x}", layout.exit_label)),
            ),
            (
                "epilogue_pop_count".into(),
                J::int(layout.epilogue_pop_count as i64),
            ),
            (
                "epilogue_pops".into(),
                J::Arr(layout.epilogue_pops.iter().map(|s| J::str(s)).collect()),
            ),
            (
                "instruction_count".into(),
                J::int(layout.instruction_count as i64),
            ),
            (
                "layout_changed".into(),
                J::bool(!(layout.text_size == base_text_size && layout.ret_stripped == base_ret)),
            ),
            (
                "generated_query".into(),
                J::str(rel(&paths.repo, &query_path)),
            ),
            (
                "generated_query_sha256".into(),
                J::str(sha256_file(&query_path)?),
            ),
            (
                "generated_query_equals_frozen".into(),
                J::bool(gen_query_text == frozen_text),
            ),
        ]);
        if config.statement_adaptation {
            entry_members.push((
                "maychange_added_regs".into(),
                J::Arr(maychange_added.iter().map(|s| J::str(s)).collect()),
            ));
            entry_members.push((
                "statement_adaptation".into(),
                J::obj(vec![
                    (
                        "entry_offset_changed",
                        J::bool(layout.entry_label != 1),
                    ),
                    (
                        "entry_label",
                        J::str(format!("0x{:x}", layout.entry_label)),
                    ),
                    (
                        "maychange_added_regs",
                        J::Arr(maychange_added.iter().map(|s| J::str(s)).collect()),
                    ),
                    (
                        "reason",
                        J::str("2-byte push save slot shifts the post-push entry offset; MAYCHANGE register clobber list widened to a sound superset of the original list plus the mutated role registers"),
                    ),
                ]),
            ));
        }
        entry_members.extend(vec![
            (
                "emitter_command".into(),
                rendered_command(&paths.repo, &cmd),
            ),
            ("emitter_rc".into(), J::int(rc as i64)),
            ("emitter_stdout".into(), J::str(rel(&paths.repo, &out_log))),
            ("emitter_stderr".into(), J::str(rel(&paths.repo, &err_log))),
            ("route_lines".into(), J::Arr(route_lines)),
            ("wrote".into(), wrote),
            (
                "answer".into(),
                if rc == 0 {
                    J::str(rel(&paths.repo, &answer_path))
                } else {
                    J::Null
                },
            ),
            ("answer_sha256".into(), answer_sha),
            ("answer_bytes".into(), answer_bytes),
            ("refusal_class".into(), refusal_class),
            ("refusal_text".into(), refusal_text),
            ("metadata".into(), meta),
            ("labels_and_targets_preserved".into(), J::bool(true)),
            ("object_control_flow_preserved".into(), J::bool(true)),
        ]);
        variants.push(J::obj(entry_members));
        let status = if rc == 0 {
            "emitted".to_string()
        } else {
            classify_refusal(&err).to_string()
        };
        let sha_short: String = obj_sha.chars().take(12).collect();
        if config.statement_adaptation {
            println!(
                "[{name}] variant {index:03} (cand {cand_index:03}): ret=0x{:x} span=0x{:x} entry=0x{:x} exit=0x{:x} maychange_add={} object={sha_short} {status}",
                layout.ret_stripped,
                layout.span,
                layout.entry_label,
                layout.exit_label,
                py_list_str(&maychange_added)
            );
        } else {
            println!(
                "[{name}] variant {index:03} (cand {cand_index:03}): ret=0x{:x} span=0x{:x} exit=0x{:x} object={sha_short} {status}",
                layout.ret_stripped,
                layout.span,
                layout.exit_label
            );
        }
    }
    if let Some(limit) = target {
        if variants.len() < limit {
            eprintln!(
                "{}: WARNING {name}: only {}/{} sound distinct variants from {} candidates",
                config.tool_name,
                variants.len(),
                limit,
                specs.len()
            );
        }
    }
    let emitted: Vec<&J> = variants
        .iter()
        .filter(|v| get_i64(v, "emitter_rc") == Some(0))
        .collect();
    let refused: Vec<&J> = variants
        .iter()
        .filter(|v| get_i64(v, "emitter_rc") != Some(0))
        .collect();
    let mut refusal_counts: Vec<(String, i64)> = Vec::new();
    for v in &refused {
        let key = get_str(v, "refusal_class").unwrap_or("").to_string();
        insert_counter(&mut refusal_counts, &key);
    }
    let mut answer_hashes: Vec<(String, Vec<i64>)> = Vec::new();
    for v in &emitted {
        let sha = get_str(v, "answer_sha256").unwrap_or("").to_string();
        let index = get_i64(v, "index").unwrap_or(0);
        if let Some((_, indices)) = answer_hashes.iter_mut().find(|(k, _)| *k == sha) {
            indices.push(index);
        } else {
            answer_hashes.push((sha, vec![index]));
        }
    }
    let mut sorted_groups: Vec<(String, Vec<i64>)> = answer_hashes.clone();
    sorted_groups.sort_by(|a, b| a.0.cmp(&b.0));
    let answer_sha_groups = J::obj(
        sorted_groups
            .iter()
            .map(|(sha, indices)| {
                (
                    sha.clone(),
                    J::Arr(indices.iter().map(|i| J::int(*i)).collect()),
                )
            })
            .collect::<Vec<_>>(),
    );
    let duplicate_answers = J::obj(
        answer_hashes
            .iter()
            .filter(|(_, indices)| indices.len() > 1)
            .map(|(sha, indices)| {
                (
                    sha.clone(),
                    J::Arr(indices.iter().map(|i| J::int(*i)).collect()),
                )
            })
            .collect::<Vec<_>>(),
    );
    let percent = if variants.is_empty() {
        0.0
    } else {
        py_round(100.0 * emitted.len() as f64 / variants.len() as f64, 2)
    };
    let result = J::obj(vec![
        ("description".to_string(), J::str(description)),
        (
            "target".to_string(),
            target.map(|t| J::int(t as i64)).unwrap_or(J::Null),
        ),
        (
            "candidates_generated".to_string(),
            J::int(specs.len() as i64),
        ),
        ("candidates_consumed".to_string(), J::int(consumed as i64)),
        ("attempts".to_string(), J::int(attempted as i64)),
        (
            "assembled_ok".to_string(),
            J::int((attempted - assemble_failures.len()) as i64),
        ),
        (
            "distinct_selected".to_string(),
            J::int(variants.len() as i64),
        ),
        (
            "skipped_total".to_string(),
            J::int(
                (duplicates.len()
                    + assemble_failures.len()
                    + source_checks_failures.len()
                    + layout_failures.len()
                    + control_flow_failures.len()) as i64,
            ),
        ),
        ("duplicates_skipped".to_string(), J::Arr(duplicates.clone())),
        ("assemble_failures".to_string(), J::Arr(assemble_failures)),
        (
            "source_checks_failures".to_string(),
            J::Arr(source_checks_failures),
        ),
        ("layout_failures".to_string(), J::Arr(layout_failures)),
        (
            "control_flow_failures".to_string(),
            J::Arr(control_flow_failures),
        ),
        ("emitted".to_string(), J::int(emitted.len() as i64)),
        ("refused".to_string(), J::int(refused.len() as i64)),
        (
            "emission_pass_rate".to_string(),
            J::obj(vec![
                (
                    "emitted_over_total".to_string(),
                    J::str(format!("{}/{}", emitted.len(), variants.len())),
                ),
                ("percent".to_string(), J::Float(percent)),
            ]),
        ),
        (
            "refusal_class_counts".to_string(),
            counter_json(&refusal_counts),
        ),
        (
            "distinct_answer_hashes".to_string(),
            J::int(answer_hashes.len() as i64),
        ),
        ("answer_sha_groups".to_string(), answer_sha_groups),
        ("duplicate_answer_groups".to_string(), duplicate_answers),
        ("variants".to_string(), J::Arr(variants.clone())),
    ]);
    Ok(OperatorResult {
        json: result,
        variants,
        duplicates,
    })
}

// ---------------------------------------------------------------------------
// CLI
// ---------------------------------------------------------------------------

struct GenArgs {
    seed_register: i64,
    seed_substitution: i64,
    out_root: Option<String>,
    manifest: Option<String>,
    help: bool,
}

fn env_int(name: &str, default: i64) -> WResult<i64> {
    match std::env::var(name) {
        Err(_) => Ok(default),
        Ok(value) => value
            .trim()
            .parse::<i64>()
            .map_err(|_| WError::Runtime("invalid literal for int()".to_string())),
    }
}

fn parse_args(config: &WidenedConfig, argv: &[String]) -> WResult<GenArgs> {
    let mut args = GenArgs {
        seed_register: env_int("TEKMERION_SEED_REGISTER", config.seed_register)?,
        seed_substitution: env_int("TEKMERION_SEED_SUBSTITUTION", config.seed_substitution)?,
        out_root: std::env::var("TEKMERION_OUT_ROOT").ok(),
        manifest: std::env::var("TEKMERION_MANIFEST").ok(),
        help: false,
    };
    let mut i = 0usize;
    while i < argv.len() {
        let arg = &argv[i];
        let (flag, inline) = match arg.split_once('=') {
            Some((f, v)) => (f, Some(v.to_string())),
            None => (arg.as_str(), None),
        };
        let mut take = |i: &mut usize| -> WResult<String> {
            if let Some(v) = inline.clone() {
                return Ok(v);
            }
            *i += 1;
            argv.get(*i)
                .cloned()
                .ok_or_else(|| WError::Runtime(format!("argument {flag}: expected one argument")))
        };
        match flag {
            "-h" | "--help" => args.help = true,
            "--seed-register" => {
                let value = take(&mut i)?;
                args.seed_register = value.parse::<i64>().map_err(|_| {
                    WError::Runtime(format!(
                        "argument --seed-register: invalid int value: '{value}'"
                    ))
                })?;
            }
            "--seed-substitution" => {
                let value = take(&mut i)?;
                args.seed_substitution = value.parse::<i64>().map_err(|_| {
                    WError::Runtime(format!(
                        "argument --seed-substitution: invalid int value: '{value}'"
                    ))
                })?;
            }
            "--out-root" => args.out_root = Some(take(&mut i)?),
            "--manifest" => args.manifest = Some(take(&mut i)?),
            other => return Err(WError::Runtime(format!("unrecognized arguments: {other}"))),
        }
        i += 1;
    }
    Ok(args)
}

pub fn run_cli(config: &WidenedConfig, argv: &[String], repo: &Path) -> i32 {
    match run_cli_inner(config, argv, repo) {
        Ok(code) => code,
        Err(WError::Die(message)) => {
            eprintln!(
                "{}: {message} (refusing; nothing is fetched)",
                config.tool_name
            );
            2
        }
        Err(WError::Runtime(message)) => {
            eprintln!("{message}");
            1
        }
    }
}

fn run_cli_inner(config: &WidenedConfig, argv: &[String], repo: &Path) -> WResult<i32> {
    let args = parse_args(config, argv)?;
    if args.help {
        println!("usage: generate_cmadd_variants.py [-h] [--seed-register SEED_REGISTER] [--seed-substitution SEED_SUBSTITUTION] [--out-root OUT_ROOT] [--manifest MANIFEST]");
        return Ok(0);
    }
    if config.seed_substitution_active {
        if args.seed_register != config.seed_register
            || args.seed_substitution != config.seed_substitution
        {
            return die(format!(
                "seed override is not supported for the frozen {} population",
                config.experiment
            ));
        }
        if config.prior_seeds.contains(&args.seed_register)
            || config.prior_seeds.contains(&args.seed_substitution)
        {
            return die("fresh seed collides with a prior experiment seed");
        }
        if args.seed_register == args.seed_substitution {
            return die("operator seeds must be distinct");
        }
    } else {
        if args.seed_register != config.seed_register {
            return die(format!(
                "seed override is not supported for the frozen {} population",
                config.experiment
            ));
        }
        if config.prior_seeds.contains(&args.seed_register) {
            return die("fresh seed collides with a prior experiment seed");
        }
    }
    let paths = Paths::new(
        config,
        repo,
        args.out_root.as_deref(),
        args.manifest.as_deref(),
    );
    check_inputs(&paths)?;
    for dir in [
        &paths.src_dir,
        &paths.obj_dir,
        &paths.ans_dir,
        &paths.log_dir,
        &paths.query_dir,
        &paths.pre_dir,
        &paths.s2n_obj_dir,
    ] {
        ensure_dir(dir)?;
    }
    if let Some(parent) = paths.manifest.parent() {
        ensure_dir(parent)?;
    }
    clean_stale(&paths, config.tag)?;

    let freeze_before = verify_frozen(config, repo)?;
    let original_src_sha = sha256_file(&paths.original_src)?;
    let original_obj_sha = sha256_file(&paths.original_obj)?;
    let frozen_query_sha = sha256_file(&paths.frozen_query)?;
    if original_src_sha != EXPECTED_ORIGINAL_SRC_SHA256 {
        return die("original bignum_cmadd.S sha256 differs from the brief");
    }
    if original_obj_sha != EXPECTED_ORIGINAL_OBJ_SHA256 {
        return die("original bignum_cmadd.o sha256 differs from the brief");
    }
    if frozen_query_sha != EXPECTED_FROZEN_QUERY_SHA256 {
        return die("frozen cmadd statement sha256 differs from the brief");
    }

    let original_text = fs::read_to_string(&paths.original_src)?;
    let frozen_text = fs::read_to_string(&paths.frozen_query)?;
    let base_layout = decode_layout_exact(&paths.original_obj, config.statement_adaptation)?;
    let (frozen_span, frozen_entry, frozen_exit) = if config.statement_adaptation {
        parse_query_layout(&frozen_text)?
    } else {
        let (span, exit) = parse_frozen_layout_plain(&frozen_text)?;
        (span, 1, exit)
    };
    if base_layout.ret_full != 0x83 || base_layout.ret_stripped != 0x7f {
        return die(format!(
            "unexpected original ret offsets: {{'ret_full': {}, 'ret_stripped': {}, 'text_size': {}, 'span': {}, 'exit_label': {}}}",
            base_layout.ret_full,
            base_layout.ret_stripped,
            base_layout.text_size,
            base_layout.span,
            base_layout.exit_label
        ));
    }
    if config.statement_adaptation {
        if frozen_span != base_layout.span
            || frozen_entry != base_layout.entry_label
            || frozen_exit != base_layout.exit_label
        {
            return die(format!(
                "original layout does not match frozen query: object=({:#x},{:#x},{:#x}) query=({:#x},{:#x},{:#x})",
                base_layout.span,
                base_layout.entry_label,
                base_layout.exit_label,
                frozen_span,
                frozen_entry,
                frozen_exit
            ));
        }
    } else if frozen_span != base_layout.span || frozen_exit != base_layout.exit_label {
        return die(format!(
            "original layout does not match frozen query: object=({:#x},{:#x}) query=({:#x},{:#x})",
            base_layout.span, base_layout.exit_label, frozen_span, frozen_exit
        ));
    }
    if config.statement_adaptation {
        match generate_query_adapted(&frozen_text, frozen_span, frozen_exit, 1, &[]) {
            Ok(query) if query == frozen_text => {}
            Ok(_) => {
                return die("generated original query is not byte-identical to the frozen query");
            }
            Err(_) => {
                return die("generated original query is not byte-identical to the frozen query");
            }
        }
    } else if generate_query_plain(&frozen_text, frozen_span, frozen_exit)? != frozen_text {
        return die("generated original query is not byte-identical to the frozen query");
    }
    if base_layout.text_size - ENDBR64_BYTES != frozen_span {
        return die("original .text size minus endbr64 does not equal the frozen span");
    }

    let pre = Command::new(GCC)
        .arg("-E")
        .arg(format!("-I{}", paths.include.display()))
        .arg(&paths.original_src)
        .output()
        .map_err(|e| WError::Runtime(format!("{e}")))?;
    if !pre.status.success() {
        return die(format!(
            "preprocessing failed: {}",
            String::from_utf8_lossy(&pre.stderr)
        ));
    }
    let plain_text = am::clean_preprocessed(&String::from_utf8_lossy(&pre.stdout));
    let plain_path = paths.pre_dir.join("original.clean.S");
    fs::write(&plain_path, plain_text.as_bytes())?;
    let pre_obj = paths.pre_dir.join("original.clean.o");
    let (ok, err) = gv::assemble(&plain_path, &pre_obj, &paths.include);
    if !ok {
        return die(format!("preprocessed original failed to assemble: {err}"));
    }
    if sha256_file(&pre_obj)? != original_obj_sha {
        return die(
            "preprocessed original does not assemble byte-identically to the sealed object",
        );
    }

    let base_items = am::parse(&plain_text);
    let base_source_sig = source_control_signature(&base_items);
    let mut base_obj_sig = object_control_signature(&paths.original_obj)?;
    base_obj_sig.insert("sha256", J::str(&original_obj_sha));

    let baseline_answer = paths.ans_dir.join("original.answer");
    let (base_cmd, base_rc, base_out, base_err) = run_emitter_cmadd(
        &paths.repo,
        &paths.emit,
        &paths.original_obj,
        &paths.frozen_query,
        &baseline_answer,
    );
    fs::write(paths.log_dir.join("original.out"), base_out.as_bytes())?;
    fs::write(paths.log_dir.join("original.err"), base_err.as_bytes())?;
    if base_rc != 0 {
        return die(format!(
            "baseline emitter failed rc={base_rc}: {}",
            base_err.trim()
        ));
    }
    let base_answer_sha = sha256_file(&baseline_answer)?;
    let base_answer_bytes = fs::metadata(&baseline_answer)?.len();
    if base_answer_sha != EXPECTED_BASELINE_ANSWER_SHA256 {
        return die(format!(
            "baseline answer sha256 {base_answer_sha} differs from sealed original {EXPECTED_BASELINE_ANSWER_SHA256}"
        ));
    }
    if base_answer_bytes != EXPECTED_BASELINE_ANSWER_BYTES {
        return die(format!(
            "baseline answer bytes {base_answer_bytes} differ from sealed original {EXPECTED_BASELINE_ANSWER_BYTES}"
        ));
    }

    let own_dir = repo.join(format!("research/experiments/{}", config.tag));
    let prior = load_prior_digest_sources(repo, &own_dir, None)?;
    let prior_digests: BTreeSet<String> = prior.sources.keys().cloned().collect();
    let mut global_seen: BTreeSet<String> = prior_digests.clone();
    global_seen.insert(original_obj_sha.clone());

    let pool_info = decode_register_pool(&original_text, &paths.original_obj)?;
    let fresh_assignments = fresh_register_assignments(&pool_info);
    let catalogue = if config.seed_substitution_active {
        Some(substitution_catalogue(&plain_text)?)
    } else {
        None
    };
    let register_specs =
        register_permutation_specs(&original_text, args.seed_register, &pool_info)?;
    let subst_specs = if config.seed_substitution_active {
        Some(instruction_substitution_specs(
            &plain_text,
            args.seed_substitution,
        )?)
    } else {
        None
    };

    println!(
        "register_permutation: pool={} caller={} callee={} safe_total={} fresh={}{}",
        py_list_str(&pool_info.allocatable_pool),
        py_list_str(&pool_info.caller_saved_pool),
        py_list_str(&pool_info.callee_saved_pool),
        pool_info.safe_assignments.len(),
        fresh_assignments.len(),
        if config.statement_adaptation {
            format!(
                " entry=0x{:x} frozen_entry=0x{:x}",
                base_layout.entry_label, frozen_entry
            )
        } else {
            String::new()
        }
    );
    if let Some(cat) = &catalogue {
        let mut forms_keys: Vec<String> = cat
            .forms
            .as_obj()
            .map(|m| m.iter().map(|(k, _)| k.clone()).collect())
            .unwrap_or_default();
        forms_keys.sort();
        println!(
            "instruction_substitution: forms={} sound_candidates={} refused_candidates={} specs={}",
            py_list_str(&forms_keys),
            cat.sound.len(),
            cat.refused.len(),
            subst_specs.as_ref().map(|s| s.len()).unwrap_or(0)
        );
    }

    let mut operator_results: Vec<(String, OperatorResult)> = Vec::new();
    let mut global_seen_for_ops = global_seen.clone();
    let reg_result = process_operator(
        config,
        &paths,
        "register_permutation",
        config.register_description,
        &register_specs,
        Some(config.register_target),
        &base_items,
        &base_obj_sig,
        &base_source_sig,
        &mut global_seen_for_ops,
        base_layout.text_size,
        base_layout.ret_stripped,
        &prior,
    )?;
    operator_results.push(("register_permutation".to_string(), reg_result));
    if config.seed_substitution_active {
        let subst_result = process_operator(
            config,
            &paths,
            "instruction_substitution",
            config.substitution_description,
            subst_specs.as_ref().unwrap(),
            Some(config.substitution_target),
            &base_items,
            &base_obj_sig,
            &base_source_sig,
            &mut global_seen_for_ops,
            base_layout.text_size,
            base_layout.ret_stripped,
            &prior,
        )?;
        operator_results.push(("instruction_substitution".to_string(), subst_result));
    }
    global_seen = global_seen_for_ops;

    let freeze_after = verify_frozen(config, repo)?;
    let freeze_identical = FreezeRecord::freeze_identical(&freeze_before, &freeze_after);
    if !freeze_identical {
        return die("live freeze changed during generation");
    }
    if freeze_before.git_revision != freeze_after.git_revision {
        return die("git revision changed during generation");
    }

    let all_variants: Vec<J> = operator_results
        .iter()
        .flat_map(|(_, result)| result.variants.iter().cloned())
        .collect();
    let all_digests: Vec<String> = all_variants
        .iter()
        .map(|v| get_str(v, "object_sha256").unwrap_or("").to_string())
        .collect();
    let mut digest_counts: Vec<(String, i64)> = Vec::new();
    for sha in &all_digests {
        insert_counter(&mut digest_counts, sha);
    }
    let repeated: Vec<(String, i64)> = digest_counts
        .iter()
        .filter(|(_, n)| *n > 1)
        .cloned()
        .collect();
    if !repeated.is_empty() {
        let rendered = format!(
            "{{{}}}",
            repeated
                .iter()
                .map(|(k, v)| format!("{}: {v}", gov_util::py_repr(k)))
                .collect::<Vec<_>>()
                .join(", ")
        );
        return die(format!(
            "duplicate object digests across selected variants: {rendered}"
        ));
    }
    if all_digests.contains(&original_obj_sha) {
        return die("a mutated variant object equals the original object digest");
    }

    let mut seeds_members: Vec<(String, J)> = vec![(
        "register_permutation".to_string(),
        J::int(args.seed_register),
    )];
    if config.seed_substitution_active {
        seeds_members.push((
            "instruction_substitution".to_string(),
            J::int(args.seed_substitution),
        ));
    }
    let mut sorted_prior_seeds = config.prior_seeds.to_vec();
    sorted_prior_seeds.sort_unstable();
    seeds_members.push((
        "prior_seeds".to_string(),
        J::Arr(sorted_prior_seeds.iter().map(|v| J::int(*v)).collect()),
    ));
    seeds_members.push((
        "fresh_seed_note".to_string(),
        J::str(config.fresh_seed_note),
    ));
    let mut targets_members: Vec<(String, J)> = vec![(
        "register_permutation".to_string(),
        J::int(config.register_target as i64),
    )];
    if config.seed_substitution_active {
        targets_members.push((
            "instruction_substitution".to_string(),
            J::int(config.substitution_target as i64),
        ));
    }
    let original_map = RoleMap {
        i: "r10".into(),
        h: "r11".into(),
        r: "rbx".into(),
    };
    let excluded_five: Vec<J> = prior_exhaustive_role_maps()
        .into_iter()
        .filter(|m| *m != original_map)
        .map(|m| m.to_json())
        .collect();
    let mut register_pool_members: Vec<(String, J)> = match pool_info.to_json() {
        J::Obj(m) => m,
        _ => Vec::new(),
    };
    register_pool_members.push(("excluded_original".into(), original_map.to_json()));
    register_pool_members.push((
        "excluded_prior_exhaustive_five".into(),
        J::Arr(excluded_five),
    ));
    register_pool_members.push(("excluded_count".into(), J::int(6)));
    register_pool_members.push((
        "fresh_assignments_count".into(),
        J::int(fresh_assignments.len() as i64),
    ));
    register_pool_members.push((
        "fresh_assignments".into(),
        J::Arr(
            fresh_assignments
                .iter()
                .map(|a| {
                    J::obj(vec![
                        ("role_map".to_string(), a.role_map.to_json()),
                        ("save_slot".to_string(), J::str(&a.save_slot)),
                    ])
                })
                .collect(),
        ),
    ));

    let mut manifest_members: Vec<(String, J)> = vec![
        ("experiment".to_string(), J::str(config.experiment)),
        ("task".to_string(), J::str(config.manifest_task)),
        (
            "generator".to_string(),
            J::str(format!(
                "src/bin/experiment_{}_generate_cmadd_variants.rs",
                config.tag
            )),
        ),
        (
            "generator_sha256".to_string(),
            J::str(sha256_file(&repo.join(format!(
                "src/bin/experiment_{}_generate_cmadd_variants.rs",
                config.tag
            )))?),
        ),
        (
            "operators_order".to_string(),
            J::Arr(config.operators.iter().map(|s| J::str(*s)).collect()),
        ),
        ("seeds".to_string(), J::obj(seeds_members)),
        ("targets".to_string(), J::obj(targets_members)),
        (
            "fixed_abi".to_string(),
            J::obj(
                FIXED_ABI
                    .iter()
                    .map(|(k, v)| ((*k).to_string(), J::str(*v)))
                    .collect::<Vec<_>>(),
            ),
        ),
        ("register_pool".to_string(), J::obj(register_pool_members)),
    ];
    if config.statement_adaptation {
        manifest_members.push((
            "statement_adaptation".to_string(),
            J::obj(vec![
                (
                    "scope",
                    J::str("register_permutation variants only"),
                ),
                (
                    "entry_offset",
                    J::str("the frozen query enters at pc+1 after the 1-byte push rbx; variants whose 2-byte push r12-r15 save slot shifts the post-push entry to pc+2 adapt the entry token"),
                ),
                (
                    "maychange",
                    J::str("the single MAYCHANGE register-clobber list is widened to a sound superset: original allowed registers plus every role register written by the mutated object; no original allowed register is removed"),
                ),
                (
                    "other_terms",
                    J::str("unchanged; reverse-substitution round-trip checked"),
                ),
            ]),
        ));
    }
    if let Some(cat) = &catalogue {
        manifest_members.push((
            "substitution_catalogue".to_string(),
            J::obj(vec![
                ("forms".to_string(), cat.forms.clone()),
                ("stage_reasons".to_string(), cat.stage_reasons.clone()),
                ("candidates_total".to_string(), J::int(cat.raw.len() as i64)),
                (
                    "sound_candidates".to_string(),
                    J::int(cat.sound.len() as i64),
                ),
                (
                    "refused_candidates".to_string(),
                    J::int(cat.refused.len() as i64),
                ),
                (
                    "candidates".to_string(),
                    J::Arr(cat.raw.iter().map(|c| c.to_json(false)).collect()),
                ),
                (
                    "refused".to_string(),
                    J::Arr(cat.refused.iter().map(|c| c.to_json(true)).collect()),
                ),
            ]),
        ));
        manifest_members.push((
            "substitution_sites".to_string(),
            J::Arr(cat.sound.iter().map(|c| c.to_json(true)).collect()),
        ));
    }
    manifest_members.push((
        "provenance".to_string(),
        J::obj(vec![
            ("original_source".to_string(), J::str(rel(repo, &paths.original_src))),
            ("original_source_sha256".to_string(), J::str(original_src_sha)),
            ("original_object".to_string(), J::str(rel(repo, &paths.original_obj))),
            ("original_object_sha256".to_string(), J::str(&original_obj_sha)),
            ("frozen_query".to_string(), J::str(rel(repo, &paths.frozen_query))),
            ("frozen_query_sha256".to_string(), J::str(frozen_query_sha.clone())),
            ("include_dir".to_string(), J::str(rel(repo, &paths.include))),
            ("emitter".to_string(), J::str(rel(repo, &paths.emit))),
            ("emitter_sha256".to_string(), J::str(sha256_file(&paths.emit)?)),
            (
                "emitter_bytes".to_string(),
                J::int(fs::metadata(&paths.emit)?.len() as i64),
            ),
            (
                "emit_x86_cli".to_string(),
                J::str("emit_x86 --task x86.bignum_cmadd.BIGNUM_CMADD_CORRECT --query <query> --object <object> --mode answer --out <out>"),
            ),
            ("preprocessed_plain".to_string(), J::str(rel(repo, &plain_path))),
            (
                "preprocessed_sha256".to_string(),
                J::str(sha256_file(&plain_path)?),
            ),
            ("preprocessed_assembles_byte_identical".to_string(), J::bool(true)),
        ]),
    ));
    manifest_members.push(("freeze_before".to_string(), freeze_before.to_json()));
    manifest_members.push(("freeze_after".to_string(), freeze_after.to_json()));
    manifest_members.push((
        "freeze_identical_before_after".to_string(),
        J::bool(freeze_identical),
    ));
    let mut layout_members: Vec<(String, J)> = vec![
        ("endbr64_bytes_stripped".to_string(), J::int(ENDBR64_BYTES as i64)),
        (
            "exit_rule".to_string(),
            J::str("exit = first address of the trailing pop epilogue before ret, else ret itself (decoded from disassembly)"),
        ),
        (
            "original_ret_full_offset".to_string(),
            J::str(format!("0x{:x}", base_layout.ret_full)),
        ),
        (
            "original_ret_stripped_offset".to_string(),
            J::str(format!("0x{:x}", base_layout.ret_stripped)),
        ),
        (
            "original_text_size".to_string(),
            J::str(format!("0x{:x}", base_layout.text_size)),
        ),
        ("span_delta".to_string(), J::str("span = ret_stripped + 1")),
    ];
    if config.statement_adaptation {
        layout_members.push((
            "original_entry_label".to_string(),
            J::str(format!("0x{:x}", base_layout.entry_label)),
        ));
    }
    layout_members.push((
        "original_exit_label".to_string(),
        J::str(format!("0x{:x}", base_layout.exit_label)),
    ));
    layout_members.push((
        "original_epilogue_pops".to_string(),
        J::Arr(
            base_layout
                .epilogue_pops
                .iter()
                .map(|s| J::str(s))
                .collect(),
        ),
    ));
    layout_members.push((
        "frozen_span".to_string(),
        J::str(format!("0x{frozen_span:x}")),
    ));
    if config.statement_adaptation {
        layout_members.push((
            "frozen_entry".to_string(),
            J::str(format!("0x{frozen_entry:x}")),
        ));
    }
    layout_members.push((
        "frozen_exit".to_string(),
        J::str(format!("0x{frozen_exit:x}")),
    ));
    if config.statement_adaptation {
        layout_members.push((
            "entry_rule".to_string(),
            J::str("entry offset = trimmed address of the first instruction after the single leading push prologue (1 for push rbx, 2 for push r12-r15), decoded from disassembly"),
        ));
    } else {
        layout_members.push(("entry_token_unchanged".to_string(), J::str("pc + 0x1")));
    }
    layout_members.push(("verified_on_original".to_string(), J::bool(true)));
    layout_members.push((
        "original_generated_query_equals_frozen".to_string(),
        J::bool(true),
    ));
    manifest_members.push(("layout_derivation".to_string(), J::obj(layout_members)));
    manifest_members.push((
        "baseline_original".to_string(),
        J::obj(vec![
            ("object".to_string(), J::str(rel(repo, &paths.original_obj))),
            ("object_sha256".to_string(), J::str(&original_obj_sha)),
            ("query".to_string(), J::str(rel(repo, &paths.frozen_query))),
            ("query_sha256".to_string(), J::str(frozen_query_sha.clone())),
            (
                "emitter_command".to_string(),
                rendered_command(repo, &base_cmd),
            ),
            ("rc".to_string(), J::int(base_rc as i64)),
            ("answer".to_string(), J::str(rel(repo, &baseline_answer))),
            ("answer_sha256".to_string(), J::str(base_answer_sha)),
            ("answer_bytes".to_string(), J::int(base_answer_bytes as i64)),
        ]),
    ));
    let operators_json = J::obj(
        operator_results
            .iter()
            .map(|(name, result)| (name.clone(), result.json.clone()))
            .collect::<Vec<_>>(),
    );
    manifest_members.push(("operators".to_string(), operators_json));
    let mut prior_manifests: Vec<(String, ManifestMeta)> = prior
        .metadata
        .iter()
        .filter(|(_, meta)| meta.digests_count > 0)
        .cloned()
        .collect();
    prior_manifests.sort_by(|a, b| a.0.cmp(&b.0));
    let prior_manifests_json = J::Arr(
        prior_manifests
            .iter()
            .map(|(_, meta)| {
                J::obj(vec![
                    ("path".to_string(), J::str(&meta.path)),
                    ("sha256".to_string(), J::str(&meta.sha256)),
                    (
                        "digests_count".to_string(),
                        J::int(meta.digests_count as i64),
                    ),
                ])
            })
            .collect(),
    );
    let mut dup_kind_counts = Vec::new();
    for kind in ["original", "prior-manifest", "previously-selected-this-run"] {
        let mut count = 0i64;
        for (_, result) in &operator_results {
            for dup in &result.duplicates {
                if get_str(dup, "kind") == Some(kind) {
                    count += 1;
                }
            }
        }
        dup_kind_counts.push((kind.to_string(), J::int(count)));
    }
    let prior_overlap = all_digests
        .iter()
        .filter(|d| prior_digests.contains(*d))
        .count();
    let sorted_prior_digests: Vec<String> = prior_digests.iter().cloned().collect();
    manifest_members.push((
        "dedupe".to_string(),
        J::obj(vec![
            (
                "global_initial_digest".to_string(),
                J::str(&original_obj_sha),
            ),
            (
                "prior_manifest_scan_root".to_string(),
                J::str("research/experiments/xcii*/**/*.json"),
            ),
            (
                "files_scanned".to_string(),
                J::int(prior.metadata.len() as i64),
            ),
            (
                "files_with_digests".to_string(),
                J::int(prior.per_file.len() as i64),
            ),
            ("prior_manifests".to_string(), prior_manifests_json),
            (
                "prior_manifests_note".to_string(),
                J::str(config.prior_manifests_note),
            ),
            (
                "prior_digests_count".to_string(),
                J::int(prior_digests.len() as i64),
            ),
            (
                "prior_digests_union_count".to_string(),
                J::int(prior_digests.len() as i64),
            ),
            (
                "prior_digests".to_string(),
                J::Arr(sorted_prior_digests.into_iter().map(J::str).collect()),
            ),
            (
                "total_selected".to_string(),
                J::int(all_variants.len() as i64),
            ),
            (
                "distinct_object_digests".to_string(),
                J::int(digest_counts.len() as i64),
            ),
            ("all_distinct".to_string(), J::bool(repeated.is_empty())),
            (
                "original_not_in_variants".to_string(),
                J::bool(!all_digests.contains(&original_obj_sha)),
            ),
            (
                "prior_overlap_selected".to_string(),
                J::int(prior_overlap as i64),
            ),
            (
                "duplicates_skipped_by_kind".to_string(),
                J::obj(dup_kind_counts),
            ),
        ]),
    ));
    manifest_members.push((
        "kernel_verdict".to_string(),
        J::str("NOT RUN here -- emission only; the sequential sealed kernel sweep is run by run_sweep.py"),
    ));
    let manifest = J::obj(manifest_members);
    fs::write(
        &paths.manifest,
        format!("{}\n", manifest.dumps_pretty(2, false, true)).as_bytes(),
    )?;

    println!();
    for name in config.operators {
        if let Some((_, result)) = operator_results.iter().find(|(n, _)| n == name) {
            let refusal_counts_json = result
                .json
                .get("refusal_class_counts")
                .cloned()
                .unwrap_or(J::Null);
            let counts: Vec<(String, i64)> = refusal_counts_json
                .as_obj()
                .map(|m| {
                    m.iter()
                        .map(|(k, v)| (k.clone(), v.as_i64().unwrap_or(0)))
                        .collect()
                })
                .unwrap_or_default();
            let dup_len = result
                .json
                .get("duplicates_skipped")
                .and_then(J::as_arr)
                .map(|a| a.len())
                .unwrap_or(0);
            println!(
                "{:<26} attempts={} generated={} consumed={} selected={} emitted={} refused={} duplicates={} skipped={} classes={}",
                name,
                get_i64(&result.json, "attempts").unwrap_or(0),
                get_i64(&result.json, "candidates_generated").unwrap_or(0),
                get_i64(&result.json, "candidates_consumed").unwrap_or(0),
                get_i64(&result.json, "distinct_selected").unwrap_or(0),
                get_i64(&result.json, "emitted").unwrap_or(0),
                get_i64(&result.json, "refused").unwrap_or(0),
                dup_len,
                get_i64(&result.json, "skipped_total").unwrap_or(0),
                py_counter_repr(&counts)
            );
        }
    }
    println!(
        "total_variants={} distinct={}",
        all_variants.len(),
        digest_counts.len()
    );
    println!("manifest={}", rel(repo, &paths.manifest));
    Ok(0)
}
