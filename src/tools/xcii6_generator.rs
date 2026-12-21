//! Shared native engine for the XCII.655/664/666 cmadd and XCII.669/672 madd
//! variant generators (T11.131.7g).
//!
//! Native Rust port of the five prototype generators. No Python runtime is
//! used; the frozen emitter and assembler/toolchain are invoked exactly as in
//! the prototypes and all freeze/refusal gates are preserved.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::tools::asm_mutations as am;
use crate::tools::asm_mutations::Instruction;
use crate::tools::experiment_identity::resolve_path;
use crate::tools::generate_variants as gv;
use crate::tools::measurement_util::py_round;
use crate::tools::py_diff;
use crate::tools::py_json::{self, ParseOptions, J};
use crate::tools::sha256;

pub const FREE_ROLES: [&str; 3] = ["i", "h", "r"];
pub const FREE_REGS: [&str; 3] = ["r10", "r11", "rbx"];
pub const ORIGINAL_FREE: [(&str, &str); 3] = [("i", "r10"), ("h", "r11"), ("r", "rbx")];
pub const ALIAS32: [(&str, &str); 3] = [("r10", "r10d"), ("r11", "r11d"), ("rbx", "ebx")];
pub const FIXED_ROLES: [&str; 5] = ["p", "z", "c", "n", "x"];
pub const FIXED_ABI: [(&str, &str); 5] = [
    ("p", "rdi"),
    ("z", "rsi"),
    ("c", "r9"),
    ("n", "rcx"),
    ("x", "r8"),
];
pub const MUTABLE_DEFINE_NAMES: [&str; 5] = ["i", "h", "r", "hshort", "ishort"];
pub const GCC: &str = "/usr/bin/gcc";
pub const AS: &str = "/usr/bin/as";
pub const OBJDUMP: &str = "/usr/bin/objdump";

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum GenKind {
    Cmadd,
    Madd,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PriorMode {
    None,
    /// XCII.664: one prior manifest, operator blocks only.
    Single655,
    /// XCII.666: prior manifests, operator blocks only.
    CmaddMulti,
    /// XCII.669/672: prior manifests, top-level variants + operator blocks.
    MaddMulti,
}

pub struct GeneratorConfig {
    pub kind: GenKind,
    pub tool_name: &'static str,
    pub experiment: &'static str,
    pub tag: &'static str,
    pub seed_register: Option<i64>,
    pub seed_reorder: i64,
    pub seed_substitution: Option<i64>,
    pub reorder_window: usize,
    pub reorder_target: usize,
    pub reorder_candidate_target: usize,
    pub endbr64_bytes: u64,
    pub task: &'static str,
    pub theorem: &'static str,
    pub op_name: &'static str,
    pub default_out_rel: &'static str,
    pub default_manifest_rel: &'static str,
    pub default_s2n_rel: &'static str,
    pub original_src_rel: &'static str,
    pub original_obj_rel: &'static str,
    pub include_rel: &'static str,
    pub frozen_query_rel: &'static str,
    pub emit_rel: &'static str,
    pub frozen_json_rel: &'static str,
    pub cargo_lock_rel: &'static str,
    pub cap_tool_rel: &'static str,
    pub ledger_rel: &'static str,
    pub expected_original_src_sha256: &'static str,
    pub expected_original_obj_sha256: &'static str,
    pub expected_frozen_query_sha256: &'static str,
    pub expected_emitter_sha256: &'static str,
    pub expected_emit_sha256: Option<&'static str>,
    pub expected_cargo_lock_sha256: &'static str,
    pub expected_baseline_answer_sha256: &'static str,
    pub expected_baseline_answer_bytes: u64,
    pub expected_ret_full: u64,
    pub expected_ret_stripped: u64,
    pub prior_mode: PriorMode,
    pub prior_manifests: &'static [(&'static str, &'static str)],
    pub prior_madd_seeds: &'static [i64],
    pub prior_cmadd_seeds: &'static [i64],
    pub manifest_task: &'static str,
    pub fresh_seed_note: &'static str,
    pub prior_manifests_note: &'static str,
    pub reorder_description: &'static str,
    pub register_description: &'static str,
    pub substitution_description: &'static str,
    pub emitter_cli_note: &'static str,
    pub emit_timeout: &'static str,
    pub cap: &'static str,
    pub layout_exit_delta: &'static str,
    pub layout_entry_token: Option<&'static str>,
}

#[derive(Debug)]
pub enum GenError {
    /// Prototype `die(...)`: print refusal line and exit 2.
    Die(String),
    /// Other failure: print message and exit 1.
    Runtime(String),
}

impl GenError {
    pub fn runtime(message: impl Into<String>) -> Self {
        GenError::Runtime(message.into())
    }
}

impl From<std::io::Error> for GenError {
    fn from(error: std::io::Error) -> Self {
        GenError::Runtime(error.to_string())
    }
}

pub type GResult<T> = Result<T, GenError>;

pub fn sha256_bytes(data: &[u8]) -> String {
    sha256::hex(data)
}

pub fn sha256_file(path: &Path) -> GResult<String> {
    sha256::hex_file(path).map_err(GenError::Runtime)
}

pub fn rel(repo: &Path, path: &Path) -> String {
    let resolved = resolve_path(path);
    let root_resolved = resolve_path(repo);
    match resolved.strip_prefix(&root_resolved) {
        Ok(rest) => rest.to_string_lossy().replace('\\', "/"),
        Err(_) => path.to_string_lossy().into_owned(),
    }
}

fn abspath(repo: &Path, value: &str) -> PathBuf {
    let given = Path::new(value);
    if given.is_absolute() {
        resolve_path(given)
    } else {
        resolve_path(&repo.join(value))
    }
}

#[derive(Clone)]
pub struct Paths {
    pub repo: PathBuf,
    pub original_src: PathBuf,
    pub original_obj: PathBuf,
    pub include: PathBuf,
    pub frozen_query: PathBuf,
    pub emit: PathBuf,
    pub frozen_json: PathBuf,
    pub cargo_lock: PathBuf,
    pub cap_tool: PathBuf,
    pub ledger: PathBuf,
    pub default_out_root: PathBuf,
    pub default_manifest: PathBuf,
    pub default_s2n_obj_dir: PathBuf,
    pub out_root: PathBuf,
    pub manifest: PathBuf,
    pub bench: PathBuf,
    pub src_dir: PathBuf,
    pub obj_dir: PathBuf,
    pub ans_dir: PathBuf,
    pub log_dir: PathBuf,
    pub query_dir: PathBuf,
    pub pre_dir: PathBuf,
    pub s2n_obj_dir: PathBuf,
}

impl Paths {
    pub fn new(config: &GeneratorConfig, repo: &Path) -> Self {
        let repo = resolve_path(repo);
        let default_out_root = repo.join(config.default_out_rel);
        let default_manifest = repo.join(config.default_manifest_rel);
        let default_s2n_obj_dir = repo.join(config.default_s2n_rel);
        let mut paths = Paths {
            original_src: repo.join(config.original_src_rel),
            original_obj: repo.join(config.original_obj_rel),
            include: repo.join(config.include_rel),
            frozen_query: repo.join(config.frozen_query_rel),
            emit: repo.join(config.emit_rel),
            frozen_json: repo.join(config.frozen_json_rel),
            cargo_lock: repo.join(config.cargo_lock_rel),
            cap_tool: repo.join(config.cap_tool_rel),
            ledger: repo.join(config.ledger_rel),
            default_out_root: default_out_root.clone(),
            default_manifest,
            default_s2n_obj_dir: default_s2n_obj_dir.clone(),
            out_root: default_out_root.clone(),
            manifest: repo.join(config.default_manifest_rel),
            bench: default_out_root.clone(),
            src_dir: default_out_root.join("src"),
            obj_dir: default_out_root.join("obj"),
            ans_dir: default_out_root.join("answer"),
            log_dir: default_out_root.join("logs"),
            query_dir: default_out_root.join("query"),
            pre_dir: default_out_root.join("pre"),
            s2n_obj_dir: default_s2n_obj_dir,
            repo,
        };
        paths.recompute();
        paths
    }

    fn recompute(&mut self) {
        self.bench = self.out_root.clone();
        self.src_dir = self.bench.join("src");
        self.obj_dir = self.bench.join("obj");
        self.ans_dir = self.bench.join("answer");
        self.log_dir = self.bench.join("logs");
        self.query_dir = self.bench.join("query");
        self.pre_dir = self.bench.join("pre");
        self.s2n_obj_dir = self.default_s2n_obj_dir.clone();
    }

    pub fn configure(&mut self, out_root: Option<&str>, manifest: Option<&str>) {
        self.out_root = match out_root {
            Some(value) => abspath(&self.repo, value),
            None => self.default_out_root.clone(),
        };
        self.manifest = match manifest {
            Some(value) => abspath(&self.repo, value),
            None => self.default_manifest.clone(),
        };
        self.recompute();
    }

    pub fn rel(&self, path: &Path) -> String {
        rel(&self.repo, path)
    }
}

pub fn die<T>(message: impl Into<String>) -> GResult<T> {
    Err(GenError::Die(message.into()))
}

pub fn need_file(path: &Path, label: &str) -> GResult<()> {
    if !path.is_file() {
        return die(format!("missing input {label}: {}", path.display()));
    }
    Ok(())
}

pub fn need_tool(path: &Path, label: &str) -> GResult<()> {
    let ok = fs::metadata(path)
        .map(|meta| meta.is_file() && meta.permissions().mode() & 0o111 != 0)
        .unwrap_or(false);
    if !ok {
        return die(format!("missing executable {label}: {}", path.display()));
    }
    Ok(())
}

pub fn check_inputs(config: &GeneratorConfig, paths: &Paths) -> GResult<()> {
    match config.kind {
        GenKind::Cmadd => {
            need_file(&paths.original_src, "original cmadd source")?;
            need_file(&paths.original_obj, "original cmadd object")?;
        }
        GenKind::Madd => {
            need_file(&paths.original_src, "original madd source")?;
            need_file(&paths.original_obj, "original madd object")?;
        }
    }
    need_file(
        &paths.include.join("_internal_s2n_bignum_x86.h"),
        "include header",
    )?;
    match config.kind {
        GenKind::Cmadd => need_file(&paths.frozen_query, "frozen cmadd query")?,
        GenKind::Madd => need_file(&paths.frozen_query, "frozen madd query")?,
    }
    need_file(&paths.frozen_json, "sealed frozen.json")?;
    need_file(&paths.cargo_lock, "Cargo.lock")?;
    match config.prior_mode {
        PriorMode::Single655 => {
            if let Some((_, rel)) = config.prior_manifests.first() {
                need_file(&paths.repo.join(rel), "prior XCII.655 generator manifest")?;
            }
        }
        PriorMode::CmaddMulti | PriorMode::MaddMulti => {
            for (kind, rel) in config.prior_manifests {
                need_file(&paths.repo.join(rel), &format!("prior manifest ({kind})"))?;
            }
        }
        PriorMode::None => {}
    }
    need_tool(&paths.emit, "frozen emit_x86")?;
    if config.kind == GenKind::Madd {
        need_tool(&paths.cap_tool, "tools/cap.sh")?;
    }
    for (tool, label) in [(GCC, "gcc"), (AS, "as"), (OBJDUMP, "objdump")] {
        need_tool(Path::new(tool), label)?;
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Freeze verification
// ---------------------------------------------------------------------------

fn read_json(path: &Path) -> GResult<J> {
    let text = fs::read_to_string(path)
        .map_err(|error| GenError::Runtime(format!("cannot read {}: {error}", path.display())))?;
    py_json::parse(&text, ParseOptions::relaxed())
        .map_err(|error| GenError::Runtime(format!("{}: {error:?}", path.display())))
}

#[derive(Clone)]
pub struct FreezeCheck {
    pub label: String,
    pub path: String,
    pub expected_sha256: String,
    pub live_sha256: String,
    pub expected_bytes: Option<i64>,
    pub live_bytes: i64,
    pub match_ok: bool,
}

impl FreezeCheck {
    pub fn to_json(&self) -> J {
        J::obj(vec![
            ("label", J::str(&self.label)),
            ("path", J::str(&self.path)),
            ("expected_sha256", J::str(&self.expected_sha256)),
            ("live_sha256", J::str(&self.live_sha256)),
            (
                "expected_bytes",
                self.expected_bytes.map(J::int).unwrap_or(J::Null),
            ),
            ("live_bytes", J::int(self.live_bytes)),
            ("match", J::bool(self.match_ok)),
        ])
    }
}

#[derive(Clone)]
pub struct FreezeRecord {
    pub frozen_json: String,
    pub frozen_json_sha256: String,
    pub git_revision: Option<String>,
    pub checks: Vec<FreezeCheck>,
}

impl FreezeRecord {
    pub fn to_json(&self) -> J {
        J::obj(vec![
            ("frozen_json", J::str(&self.frozen_json)),
            ("frozen_json_sha256", J::str(&self.frozen_json_sha256)),
            (
                "git_revision",
                self.git_revision.clone().map(J::str).unwrap_or(J::Null),
            ),
            (
                "checks",
                J::arr(self.checks.iter().map(FreezeCheck::to_json).collect()),
            ),
            ("match", J::bool(true)),
        ])
    }

    pub fn live_hashes(&self) -> Vec<String> {
        self.checks.iter().map(|c| c.live_sha256.clone()).collect()
    }

    pub fn freeze_identical(before: &FreezeRecord, after: &FreezeRecord) -> bool {
        before.live_hashes() == after.live_hashes() && before.git_revision == after.git_revision
    }
}

pub fn verify_frozen(config: &GeneratorConfig, paths: &Paths) -> GResult<FreezeRecord> {
    let frozen = read_json(&paths.frozen_json)?;
    let mut bins: BTreeMap<String, J> = BTreeMap::new();
    if let Some(entries) = frozen.get("engine_binaries").and_then(J::as_arr) {
        for entry in entries {
            if let Some(name) = entry.get("name").and_then(J::as_str) {
                bins.insert(name.to_string(), entry.clone());
            }
        }
    }
    let emit_x86 = bins
        .get("emit_x86")
        .cloned()
        .ok_or_else(|| GenError::Runtime("frozen.json missing emit_x86".to_string()))?;
    let emit = bins
        .get("emit")
        .cloned()
        .ok_or_else(|| GenError::Runtime("frozen.json missing emit".to_string()))?;
    let lock = frozen
        .get("cargo_lock")
        .cloned()
        .ok_or_else(|| GenError::Runtime("frozen.json missing cargo_lock".to_string()))?;

    let mut checks = Vec::new();
    let mut add = |path: PathBuf, meta: &J, label: &str| -> GResult<()> {
        let expected_sha = meta
            .get("sha256")
            .and_then(J::as_str)
            .unwrap_or("")
            .to_string();
        let expected_bytes = meta.get("bytes").and_then(J::as_i64);
        let live_sha = sha256_file(&path)?;
        let live_bytes = fs::metadata(&path)
            .map_err(|e| GenError::Runtime(format!("{}: {e}", path.display())))?
            .len() as i64;
        let mut ok = live_sha == expected_sha;
        if let Some(bytes) = expected_bytes {
            ok = ok && live_bytes == bytes;
        }
        checks.push(FreezeCheck {
            label: label.to_string(),
            path: rel(&paths.repo, &path),
            expected_sha256: expected_sha,
            live_sha256: live_sha,
            expected_bytes,
            live_bytes,
            match_ok: ok,
        });
        Ok(())
    };
    let emit_x86_path = paths.repo.join(
        emit_x86
            .get("path")
            .and_then(J::as_str)
            .ok_or_else(|| GenError::Runtime("emit_x86 path missing".to_string()))?,
    );
    let emit_path = paths.repo.join(
        emit.get("path")
            .and_then(J::as_str)
            .ok_or_else(|| GenError::Runtime("emit path missing".to_string()))?,
    );
    add(emit_x86_path.clone(), &emit_x86, "emit_x86")?;
    add(emit_path.clone(), &emit, "emit")?;
    add(paths.cargo_lock.clone(), &lock, "Cargo.lock")?;
    if !checks.iter().all(|c| c.match_ok) {
        let bad: Vec<String> = checks
            .iter()
            .filter(|c| !c.match_ok)
            .map(|c| c.label.clone())
            .collect();
        return die(format!(
            "live freeze does not match {}: {}",
            rel(&paths.repo, &paths.frozen_json),
            bad.join(", ")
        ));
    }
    if sha256_file(&paths.emit)? != config.expected_emitter_sha256 {
        return die("emit_x86 does not match the frozen sha256 in the brief");
    }
    if let Some(expected_emit) = config.expected_emit_sha256 {
        if sha256_file(&emit_path)? != expected_emit {
            return die("emit does not match the frozen sha256 in the brief");
        }
    }
    if sha256_file(&paths.cargo_lock)? != config.expected_cargo_lock_sha256 {
        return die("Cargo.lock does not match the frozen sha256 in the brief");
    }
    let output = Command::new("git")
        .arg("--no-pager")
        .arg("rev-parse")
        .arg("HEAD")
        .current_dir(&paths.repo)
        .output();
    let git_revision = match output {
        Ok(out) if out.status.success() => {
            Some(String::from_utf8_lossy(&out.stdout).trim().to_string())
        }
        _ => None,
    };
    Ok(FreezeRecord {
        frozen_json: rel(&paths.repo, &paths.frozen_json),
        frozen_json_sha256: sha256_file(&paths.frozen_json)?,
        git_revision,
        checks,
    })
}

// ---------------------------------------------------------------------------
// Prior manifests / digests
// ---------------------------------------------------------------------------

fn digits64(value: &str) -> bool {
    value.len() == 64 && value.bytes().all(|b| b.is_ascii_hexdigit())
}

fn digests_from_manifest(
    data: &J,
    include_top_variants: bool,
    require64: bool,
) -> BTreeSet<String> {
    let mut digests = BTreeSet::new();
    if include_top_variants {
        if let Some(J::Arr(items)) = data.get("variants") {
            for variant in items {
                if let Some(sha) = variant.get("object_sha256").and_then(J::as_str) {
                    if !require64 || digits64(sha) {
                        digests.insert(sha.to_string());
                    }
                }
            }
        }
    }
    if let Some(J::Obj(blocks)) = data.get("operators") {
        for (_, block) in blocks {
            if let Some(J::Arr(variants)) = block.get("variants") {
                for variant in variants {
                    if let Some(sha) = variant.get("object_sha256").and_then(J::as_str) {
                        if !require64 || digits64(sha) {
                            digests.insert(sha.to_string());
                        }
                    }
                }
            }
        }
    }
    digests
}

pub struct PriorDigests {
    pub per_manifest: Vec<(String, BTreeSet<String>)>,
    pub sources: BTreeMap<String, BTreeSet<String>>,
    pub union: BTreeSet<String>,
}

impl PriorDigests {
    fn empty() -> Self {
        PriorDigests {
            per_manifest: Vec::new(),
            sources: BTreeMap::new(),
            union: BTreeSet::new(),
        }
    }
}

pub fn load_prior(config: &GeneratorConfig, paths: &Paths) -> GResult<PriorDigests> {
    match config.prior_mode {
        PriorMode::None => Ok(PriorDigests::empty()),
        PriorMode::Single655 => {
            let (_, rel_path) = config
                .prior_manifests
                .first()
                .ok_or_else(|| GenError::Runtime("missing prior manifest config".into()))?;
            let path = paths.repo.join(rel_path);
            if !path.is_file() {
                return die(format!("missing prior manifest: {}", path.display()));
            }
            let data = read_json(&path)?;
            let digests = digests_from_manifest(&data, false, false);
            if digests.is_empty() {
                return die(format!(
                    "prior manifest names no object digests: {}",
                    path.display()
                ));
            }
            let mut sources = BTreeMap::new();
            for sha in &digests {
                let mut set = BTreeSet::new();
                set.insert("prior-xcii655".to_string());
                sources.insert(sha.clone(), set);
            }
            Ok(PriorDigests {
                per_manifest: vec![("prior-xcii655".to_string(), digests.clone())],
                sources,
                union: digests,
            })
        }
        PriorMode::CmaddMulti | PriorMode::MaddMulti => {
            let include_top = config.prior_mode == PriorMode::MaddMulti;
            let require64 = config.prior_mode == PriorMode::MaddMulti;
            let mut per_manifest = Vec::new();
            let mut sources: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
            for (kind, rel_path) in config.prior_manifests {
                let path = paths.repo.join(rel_path);
                if !path.is_file() {
                    return die(format!(
                        "missing prior manifest ({kind}): {}",
                        path.display()
                    ));
                }
                let data = read_json(&path)?;
                let digests = digests_from_manifest(&data, include_top, require64);
                if digests.is_empty() {
                    return die(format!(
                        "prior manifest names no object digests ({kind}): {}",
                        path.display()
                    ));
                }
                for sha in &digests {
                    sources
                        .entry(sha.clone())
                        .or_default()
                        .insert((*kind).to_string());
                }
                per_manifest.push(((*kind).to_string(), digests));
            }
            let union: BTreeSet<String> = sources.keys().cloned().collect();
            Ok(PriorDigests {
                per_manifest,
                sources,
                union,
            })
        }
    }
}

/// Exposed for parity tests: digests loaded from the configured prior manifests.
pub fn load_prior_digests(config: &GeneratorConfig, paths: &Paths) -> GResult<BTreeSet<String>> {
    Ok(load_prior(config, paths)?.union)
}

// ---------------------------------------------------------------------------
// Layout derivation and generated query
// ---------------------------------------------------------------------------

fn parse_hex_token(text: &str, prefix: &str, suffix: &str) -> Vec<u64> {
    let mut out = Vec::new();
    let mut rest = text;
    while let Some(pos) = rest.find(prefix) {
        let after = &rest[pos + prefix.len()..];
        let Some(end) = after.find(suffix) else {
            break;
        };
        let token = &after[..end];
        if token.len() > 2
            && token.starts_with("0x")
            && token[2..]
                .chars()
                .all(|c| c.is_ascii_digit() || ('a'..='f').contains(&c))
        {
            if let Ok(value) = u64::from_str_radix(&token[2..], 16) {
                out.push(value);
            }
        }
        rest = &after[end + suffix.len()..];
    }
    out
}

fn find_rip_tokens(text: &str, kind: GenKind) -> Vec<u64> {
    let mut out = Vec::new();
    if kind == GenKind::Cmadd {
        // `read RIP s = word\s*\(\s*pc\s*\+\s*(0x[0-9a-f]+)\s*\)`
        let mut rest = text;
        while let Some(pos) = rest.find("read RIP s = word") {
            let mut after = &rest[pos + "read RIP s = word".len()..];
            after = after.trim_start_matches(|c: char| c.is_whitespace());
            let Some(after_open) = after.strip_prefix('(') else {
                rest = &rest[pos + 1..];
                continue;
            };
            let after_open = after_open.trim_start_matches(|c: char| c.is_whitespace());
            let Some(after_pc) = after_open.strip_prefix("pc") else {
                rest = &rest[pos + 1..];
                continue;
            };
            let after_pc = after_pc.trim_start_matches(|c: char| c.is_whitespace());
            let Some(after_plus) = after_pc.strip_prefix('+') else {
                rest = &rest[pos + 1..];
                continue;
            };
            let after_plus = after_plus.trim_start_matches(|c: char| c.is_whitespace());
            if let Some(hexpart) = after_plus.strip_prefix("0x") {
                let hex_len = hexpart
                    .chars()
                    .take_while(|c| c.is_ascii_digit() || ('a'..='f').contains(c))
                    .count();
                if hex_len > 0 {
                    let token = &hexpart[..hex_len];
                    let tail = hexpart[hex_len..].trim_start_matches(|c: char| c.is_whitespace());
                    if let Some(after_close) = tail.strip_prefix(')') {
                        if let Ok(value) = u64::from_str_radix(token, 16) {
                            out.push(value);
                        }
                        rest = after_close;
                        continue;
                    }
                }
            }
            rest = &rest[pos + 1..];
        }
    } else {
        // EXIT_RE = r"read RIP s = word \(pc \+ (0x[0-9a-f]+)\)"
        let mut rest = text;
        let prefix = "read RIP s = word (pc + ";
        while let Some(pos) = rest.find(prefix) {
            let after = &rest[pos + prefix.len()..];
            if let Some(hexpart) = after.strip_prefix("0x") {
                let hex_len = hexpart
                    .chars()
                    .take_while(|c| c.is_ascii_digit() || ('a'..='f').contains(c))
                    .count();
                if hex_len > 0 && hexpart[hex_len..].starts_with(')') {
                    if let Ok(value) = u64::from_str_radix(&hexpart[..hex_len], 16) {
                        out.push(value);
                    }
                    rest = &hexpart[hex_len + 1..];
                    continue;
                }
            }
            rest = &rest[pos + 1..];
        }
    }
    out
}

fn py_list_repr_strings(items: &[String]) -> String {
    format!(
        "[{}]",
        items
            .iter()
            .map(|s| format!("'{s}'"))
            .collect::<Vec<_>>()
            .join(", ")
    )
}

pub fn parse_frozen_layout(kind: GenKind, text: &str) -> GResult<(u64, u64)> {
    let spans = parse_hex_token(text, "(word pc,", ")");
    if spans.len() != 1 {
        let repr = format!(
            "[{}]",
            spans
                .iter()
                .map(|v| format!("'0x{v:x}'"))
                .collect::<Vec<_>>()
                .join(", ")
        );
        return Err(GenError::Runtime(format!(
            "expected one (word pc,0x...) span token, found {repr}"
        )));
    }
    let rips = find_rip_tokens(text, kind);
    match kind {
        GenKind::Cmadd => {
            if rips.len() != 2 {
                let repr = format!(
                    "[{}]",
                    rips.iter()
                        .map(|v| format!("'0x{v:x}'"))
                        .collect::<Vec<_>>()
                        .join(", ")
                );
                return Err(GenError::Runtime(format!(
                    "expected two read-RIP offset tokens, found {repr}"
                )));
            }
            let entry = rips[0];
            let exit = rips[1];
            if entry != 1 {
                return Err(GenError::Runtime(format!(
                    "expected entry pc + 0x1, found 0x{entry:x}"
                )));
            }
            Ok((spans[0], exit))
        }
        GenKind::Madd => {
            if rips.len() != 1 {
                let repr = format!(
                    "[{}]",
                    rips.iter()
                        .map(|v| format!("'0x{v:x}'"))
                        .collect::<Vec<_>>()
                        .join(", ")
                );
                return Err(GenError::Runtime(format!(
                    "expected one exit-RIP offset token, found {repr}"
                )));
            }
            Ok((spans[0], rips[0]))
        }
    }
}

pub fn generate_query(
    kind: GenKind,
    frozen_text: &str,
    span: u64,
    exit_label: u64,
) -> GResult<String> {
    let (old_span, old_exit) = parse_frozen_layout(kind, frozen_text)?;
    let span_token = format!("(word pc,0x{old_span:x})");
    let exit_token = format!("pc + 0x{old_exit:x}");
    if frozen_text.matches(&span_token).count() != 1
        || frozen_text.matches(&exit_token).count() != 1
    {
        return Err(GenError::Runtime(
            "frozen layout tokens are not unique".to_string(),
        ));
    }
    let mut query = frozen_text.replace(&span_token, &format!("(word pc,0x{span:x})"));
    query = query.replace(&exit_token, &format!("pc + 0x{exit_label:x}"));
    let old_lines = crate::tools::gov_util::splitlines_py(frozen_text);
    let new_lines = crate::tools::gov_util::splitlines_py(&query);
    if new_lines.len() != old_lines.len() {
        return Err(GenError::Runtime(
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
        return Err(GenError::Runtime(format!(
            "generated query changed {changed} lines"
        )));
    }
    let (new_span, new_exit) = parse_frozen_layout(kind, &query)?;
    if new_span != span || new_exit != exit_label {
        return Err(GenError::Runtime(
            "generated query layout numerals did not round-trip".to_string(),
        ));
    }
    if query
        .replace(&format!("(word pc,0x{span:x})"), &span_token)
        .replace(&format!("pc + 0x{exit_label:x}"), &exit_token)
        != frozen_text
    {
        return Err(GenError::Runtime(
            "generated query changed terms other than the two layout numerals".to_string(),
        ));
    }
    Ok(query)
}

#[derive(Debug, Clone)]
pub struct Layout {
    pub ret_full: u64,
    pub ret_stripped: u64,
    pub text_size: u64,
    pub span: u64,
    pub exit_label: u64,
}

pub fn derive_layout(kind: GenKind, obj_path: &Path) -> GResult<Layout> {
    let (ret_full, ret_stripped, text_size) =
        gv::decode_layout(obj_path).map_err(|e| GenError::Runtime(e))?;
    let exit_delta = match kind {
        GenKind::Cmadd => 1u64,
        GenKind::Madd => 10u64,
    };
    Ok(Layout {
        ret_full,
        ret_stripped,
        text_size,
        span: ret_stripped + 1,
        exit_label: ret_stripped.saturating_sub(exit_delta),
    })
}

// ---------------------------------------------------------------------------
// Emitter invocation
// ---------------------------------------------------------------------------

pub fn classify_refusal(kind: GenKind, stderr: &str) -> &'static str {
    let text = stderr.trim();
    if text.is_empty() {
        return "none";
    }
    let base = gv::classify_refusal(text);
    if base != "other-error" {
        return base;
    }

    let low = text.to_lowercase();
    match kind {
        GenKind::Cmadd => {
            if low.contains("cmadd-shape-refused") {
                return "cmadd-shape-refused";
            }
            if low.contains("refused:") {
                return "refused-other";
            }
            if low.contains("deferred-op") {
                return "deferred-op";
            }
        }
        GenKind::Madd => {
            if low.contains("deferred-op") {
                return "deferred-op";
            }
            if low.contains("refused:") {
                return "refused-other";
            }
        }
    }
    "other-error"
}

fn emitter_argv(
    config: &GeneratorConfig,
    paths: &Paths,
    obj: &Path,
    query: &Path,
    out: &Path,
) -> Vec<String> {
    vec![
        paths.emit.to_string_lossy().into_owned(),
        "--task".to_string(),
        config.task.to_string(),
        "--query".to_string(),
        query.to_string_lossy().into_owned(),
        "--object".to_string(),
        obj.to_string_lossy().into_owned(),
        "--mode".to_string(),
        "answer".to_string(),
        "--out".to_string(),
        out.to_string_lossy().into_owned(),
    ]
}

pub fn capped_emitter_command(
    config: &GeneratorConfig,
    paths: &Paths,
    obj: &Path,
    query: &Path,
    out: &Path,
) -> Vec<String> {
    let mut cmd = vec![
        paths.cap_tool.to_string_lossy().into_owned(),
        "--timeout".to_string(),
        config.emit_timeout.to_string(),
        config.cap.to_string(),
        "--".to_string(),
    ];
    cmd.extend(emitter_argv(config, paths, obj, query, out));
    cmd
}

fn run_emitter_cmadd(
    config: &GeneratorConfig,
    paths: &Paths,
    obj: &Path,
    query: &Path,
    out: &Path,
) -> (Vec<String>, i32, String, String) {
    let cmd = emitter_argv(config, paths, obj, query, out);
    let output = Command::new(&cmd[0])
        .args(&cmd[1..])
        .current_dir(&paths.repo)
        .output();
    match output {
        Ok(output) => (
            cmd,
            output.status.code().unwrap_or(-1),
            String::from_utf8_lossy(&output.stdout).into_owned(),
            String::from_utf8_lossy(&output.stderr).into_owned(),
        ),
        Err(error) => (cmd, -1, String::new(), format!("{error}")),
    }
}

pub fn run_emitter_capped(
    config: &GeneratorConfig,
    paths: &Paths,
    obj: &Path,
    query: &Path,
    out: &Path,
) -> (Vec<String>, i32, String, String) {
    let cmd = capped_emitter_command(config, paths, obj, query, out);
    let ledger = resolve_path(&paths.ledger);
    let output = Command::new(&cmd[0])
        .args(&cmd[1..])
        .current_dir(&paths.repo)
        .env(
            "TEKMERION_CAP_LEDGER",
            ledger.to_string_lossy().into_owned(),
        )
        .output();
    match output {
        Ok(output) => (
            cmd,
            output.status.code().unwrap_or(-1),
            String::from_utf8_lossy(&output.stdout).into_owned(),
            String::from_utf8_lossy(&output.stderr).into_owned(),
        ),
        Err(error) => (cmd, -1, String::new(), format!("{error}")),
    }
}

fn rendered_emitter_command(repo: &Path, cmd: &[String]) -> J {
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
    J::arr(out)
}

// ---------------------------------------------------------------------------
// cmadd register rewriting
// ---------------------------------------------------------------------------

fn alias32(reg: &str) -> Option<&'static str> {
    ALIAS32.iter().find(|(k, _)| *k == reg).map(|(_, v)| *v)
}

fn value_for_define(name: &str, assignment: &[(String, String)]) -> GResult<String> {
    if FREE_ROLES.contains(&name) {
        return assignment
            .iter()
            .find(|(k, _)| k == name)
            .map(|(_, v)| v.clone())
            .ok_or_else(|| GenError::Runtime(format!("unexpected mutable define {name}")));
    }
    if name == "hshort" {
        let h = assignment
            .iter()
            .find(|(k, _)| k == "h")
            .map(|(_, v)| v.as_str())
            .unwrap_or("");
        return alias32(h)
            .map(|s| s.to_string())
            .ok_or_else(|| GenError::Runtime("unexpected mutable define hshort".into()));
    }
    if name == "ishort" {
        let i = assignment
            .iter()
            .find(|(k, _)| k == "i")
            .map(|(_, v)| v.as_str())
            .unwrap_or("");
        return alias32(i)
            .map(|s| s.to_string())
            .ok_or_else(|| GenError::Runtime("unexpected mutable define ishort".into()));
    }
    Err(GenError::Runtime(format!(
        "unexpected mutable define {name}"
    )))
}

#[derive(Debug)]
pub struct RewriteResult {
    pub source: String,
    pub changed: Vec<J>,
}

pub fn rewrite_cmadd_source(text: &str, assignment: &[(String, String)]) -> GResult<RewriteResult> {
    let keys: BTreeSet<&str> = assignment.iter().map(|(k, _)| k.as_str()).collect();
    if keys != FREE_ROLES.iter().copied().collect() {
        return Err(GenError::Runtime(
            "assignment must cover exactly i, h, r".to_string(),
        ));
    }
    let mut values: Vec<&str> = assignment.iter().map(|(_, v)| v.as_str()).collect();
    values.sort();
    let mut expected = FREE_REGS.to_vec();
    expected.sort();
    if values != expected {
        return Err(GenError::Runtime(
            "assignment must permute {r10, r11, rbx}".to_string(),
        ));
    }
    for (_, value) in assignment {
        if FIXED_ABI.iter().any(|(_, r)| *r == value) {
            return Err(GenError::Runtime(
                "assignment touches a fixed ABI register".to_string(),
            ));
        }
    }
    let is_identity = ORIGINAL_FREE
        .iter()
        .all(|(k, v)| assignment.iter().any(|(ak, av)| ak == k && av == v));
    if is_identity {
        return Err(GenError::Runtime(
            "identity register assignment is not a mutation".to_string(),
        ));
    }
    let mutable_re = crate::tools::measurement_regex::Regex::new(
        r"^(\s*#define\s+)([a-z][a-z0-9]*)(\s+)(\S+)(\s*)$",
    )
    .map_err(GenError::Runtime)?;
    let fixed_re =
        crate::tools::measurement_regex::Regex::new(r"^\s*#define\s+([a-z][a-z0-9]*)\s+(\S+)\s*$")
            .map_err(GenError::Runtime)?;

    let lines = crate::tools::gov_util::splitlines_keepends_py(text);
    let mut new_lines: Vec<String> = lines.iter().map(|s| (*s).to_string()).collect();
    let mut seen: BTreeMap<String, usize> = BTreeMap::new();
    let mut changed: Vec<J> = Vec::new();
    let mut mutable_lines: BTreeSet<usize> = BTreeSet::new();
    for (i, line) in lines.iter().enumerate() {
        let body = line.trim_end_matches(|c| c == '\r' || c == '\n');
        let ending = &line[body.len()..];
        if let Some(m) = mutable_re.full_match(body) {
            let name = m.group(body, 2).unwrap_or("");
            if MUTABLE_DEFINE_NAMES.contains(&name) {
                let prefix = m.group(body, 1).unwrap_or("");
                let sep = m.group(body, 3).unwrap_or("");
                let old_value = m.group(body, 4).unwrap_or("");
                let suffix = m.group(body, 5).unwrap_or("");
                let new_value = value_for_define(name, assignment)?;
                *seen.entry(name.to_string()).or_insert(0) += 1;
                mutable_lines.insert(i);
                let new_line = format!("{prefix}{name}{sep}{new_value}{suffix}{ending}");
                new_lines[i] = new_line.clone();
                if new_line != *line {
                    changed.push(J::obj(vec![
                        ("line", J::uint((i + 1) as u64)),
                        ("name", J::str(name)),
                        ("old", J::str(old_value)),
                        ("new", J::str(new_value)),
                        ("text", J::str(new_line.trim_end_matches('\n'))),
                    ]));
                }
            }
        }
    }
    let missing: Vec<String> = MUTABLE_DEFINE_NAMES
        .iter()
        .filter(|n| seen.get(**n).copied() != Some(1))
        .map(|n| n.to_string())
        .collect();
    if !missing.is_empty() {
        let names_repr = format!(
            "({})",
            MUTABLE_DEFINE_NAMES
                .iter()
                .map(|n| format!("'{n}'"))
                .collect::<Vec<_>>()
                .join(", ")
        );
        return Err(GenError::Runtime(format!(
            "expected one define line for each of {}, missing/extra: {}",
            names_repr,
            py_list_repr_strings(&missing)
        )));
    }
    let mut fixed_seen: Vec<(String, String)> = Vec::new();
    for (i, line) in lines.iter().enumerate() {
        let body = line.trim_end_matches(|c| c == '\r' || c == '\n');
        if let Some(m) = fixed_re.match_anchored(body) {
            let name = m.group(body, 1).unwrap_or("");
            let value = m.group(body, 2).unwrap_or("");
            if FIXED_ROLES.contains(&name) {
                fixed_seen.push((name.to_string(), value.to_string()));
                if new_lines[i] != *line {
                    return Err(GenError::Runtime(format!(
                        "fixed role define line {} changed",
                        i + 1
                    )));
                }
            }
        }
    }
    let expected_fixed: Vec<(String, String)> = FIXED_ABI
        .iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect();
    if fixed_seen != expected_fixed {
        let map_repr = format!(
            "{{{}}}",
            fixed_seen
                .iter()
                .map(|(k, v)| format!("'{k}': '{v}'"))
                .collect::<Vec<_>>()
                .join(", ")
        );
        return Err(GenError::Runtime(format!(
            "fixed role defines differ from expected ABI: {map_repr}"
        )));
    }
    for (i, line) in lines.iter().enumerate() {
        if !mutable_lines.contains(&i) && new_lines[i] != *line {
            return Err(GenError::Runtime(format!(
                "unexpected change outside role define lines at line {}",
                i + 1
            )));
        }
    }
    if changed.is_empty() {
        return Err(GenError::Runtime(
            "register rewrite changed no lines".to_string(),
        ));
    }
    Ok(RewriteResult {
        source: new_lines.concat(),
        changed,
    })
}

fn permutations3() -> Vec<[&'static str; 3]> {
    let mut out = Vec::new();
    let vals = FREE_REGS;
    for a in 0..3 {
        for b in 0..3 {
            if b == a {
                continue;
            }
            for c in 0..3 {
                if c == a || c == b {
                    continue;
                }
                out.push([vals[a], vals[b], vals[c]]);
            }
        }
    }
    out
}

pub fn register_permutation_specs(original_text: &str, seed: i64) -> GResult<Vec<J>> {
    let mut perms: Vec<[&'static str; 3]> = permutations3()
        .into_iter()
        .filter(|perm| {
            let assignment: Vec<(String, String)> = FREE_ROLES
                .iter()
                .zip(perm.iter())
                .map(|(r, v)| (r.to_string(), v.to_string()))
                .collect();
            !ORIGINAL_FREE
                .iter()
                .all(|(k, v)| assignment.iter().any(|(ak, av)| ak == k && av == v))
        })
        .collect();
    if perms.len() != 5 {
        return Err(GenError::Runtime(format!(
            "expected 5 non-identity permutations, got {}",
            perms.len()
        )));
    }
    am::PyRandom::new(seed).shuffle(&mut perms);
    let mut out = Vec::new();
    for perm in perms {
        let assignment: Vec<(String, String)> = FREE_ROLES
            .iter()
            .zip(perm.iter())
            .map(|(r, v)| (r.to_string(), v.to_string()))
            .collect();
        let rewritten = rewrite_cmadd_source(original_text, &assignment)?;
        let i_reg = &perm[0];
        let h_reg = &perm[1];
        let r_reg = &perm[2];
        let diff = py_diff::unified_diff(
            original_text,
            &rewritten.source,
            "bignum_cmadd.S",
            &format!("bignum_cmadd_reg_{i_reg}_{h_reg}_{r_reg}.S"),
        );
        let role_map = J::obj(vec![
            ("i", J::str(*i_reg)),
            ("h", J::str(*h_reg)),
            ("r", J::str(*r_reg)),
        ]);
        let fixed_abi = J::obj(vec![
            ("p", J::str("rdi")),
            ("z", J::str("rsi")),
            ("c", J::str("r9")),
            ("n", J::str("rcx")),
            ("x", J::str("r8")),
        ]);
        let alias_h = alias32(h_reg).unwrap_or("");
        let alias_i = alias32(i_reg).unwrap_or("");
        let meta = J::obj(vec![
            ("operator", J::str("register_permutation")),
            ("role_map", role_map),
            ("fixed_abi", fixed_abi),
            (
                "alias_map",
                J::obj(vec![
                    ("hshort", J::str(alias_h)),
                    ("ishort", J::str(alias_i)),
                ]),
            ),
            ("changed_define_lines", J::arr(rewritten.changed.clone())),
            (
                "changed_define_line_count",
                J::uint(rewritten.changed.len() as u64),
            ),
            ("source_diff", J::str(diff)),
        ]);
        out.push(J::obj(vec![
            ("source", J::str(rewritten.source)),
            ("meta", meta),
        ]));
    }
    Ok(out)
}

// ---------------------------------------------------------------------------
// Conservative schedule / substitution specs
// ---------------------------------------------------------------------------

pub fn schedule_reordering_specs(
    config: &GeneratorConfig,
    plain_text: &str,
    seed: i64,
    window: usize,
    n_candidates: usize,
) -> Vec<J> {
    let items = am::parse(plain_text);
    let op = config.op_name;
    am::generate_reorders(&items, seed, n_candidates, window)
        .into_iter()
        .map(|mut spec| {
            let source = spec
                .get("source")
                .and_then(J::as_str)
                .unwrap_or("")
                .to_string();
            let diff = py_diff::unified_diff(
                plain_text,
                &source,
                &format!("bignum_{op}.clean.S"),
                &format!("bignum_{op}_reordered.S"),
            );
            if let Some(meta) = spec.get_mut("meta") {
                meta.insert("operator", J::str("schedule_reordering"));
                meta.insert("window", J::uint(window as u64));
                meta.insert("seed", J::int(seed));
                meta.insert("source_diff", J::str(diff));
            }
            spec
        })
        .collect()
}

pub fn instruction_substitution_specs(plain_text: &str, seed: i64) -> Vec<J> {
    let items = am::parse(plain_text);
    am::generate_substitutions(&items, seed, 0)
        .into_iter()
        .map(|mut spec| {
            let source = spec
                .get("source")
                .and_then(J::as_str)
                .unwrap_or("")
                .to_string();
            let diff = py_diff::unified_diff(
                plain_text,
                &source,
                "bignum_cmadd.clean.S",
                "bignum_cmadd_substituted.S",
            );
            if let Some(meta) = spec.get_mut("meta") {
                meta.insert("operator", J::str("instruction_substitution"));
                meta.insert("seed", J::int(seed));
                meta.insert("source_diff", J::str(diff));
            }
            spec
        })
        .collect()
}

// ---------------------------------------------------------------------------
// Signature checks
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
        ("labels", J::arr(labels)),
        ("control", J::arr(control)),
    ])
}

pub fn object_control_signature(obj_path: &Path) -> GResult<J> {
    let output = Command::new(OBJDUMP)
        .arg("-d")
        .arg("--no-show-raw-insn")
        .arg(obj_path)
        .output()
        .map_err(|error| {
            GenError::Runtime(format!(
                "objdump failed for {}: {error}",
                obj_path.display()
            ))
        })?;
    if !output.status.success() {
        return Err(GenError::Runtime(format!(
            "objdump failed for {}: {}",
            obj_path.display(),
            String::from_utf8_lossy(&output.stderr)
        )));
    }
    let text = String::from_utf8_lossy(&output.stdout);
    let label_re = crate::tools::measurement_regex::Regex::new(r"^([0-9a-f]+) <([^>]+)>:$")
        .map_err(GenError::Runtime)?;
    let insn_re =
        crate::tools::measurement_regex::Regex::new(r"^\s*([0-9a-f]+):\s+([A-Za-z0-9_.]+)\s*(.*)$")
            .map_err(GenError::Runtime)?;
    let target_re =
        crate::tools::measurement_regex::Regex::new(r"<([^>]+)>").map_err(GenError::Runtime)?;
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
        ("labels", J::arr(labels)),
        ("edges", J::arr(edges)),
    ]))
}

pub fn preprocess_clean(paths: &Paths, src_path: &Path) -> GResult<String> {
    let output = Command::new(GCC)
        .arg("-E")
        .arg(format!("-I{}", paths.include.display()))
        .arg(src_path)
        .output()
        .map_err(|error| GenError::Runtime(format!("{error}")))?;
    if !output.status.success() {
        return Err(GenError::Runtime(
            String::from_utf8_lossy(&output.stderr).into_owned(),
        ));
    }
    Ok(am::clean_preprocessed(&String::from_utf8_lossy(
        &output.stdout,
    )))
}

// ---------------------------------------------------------------------------
// Population generation
// ---------------------------------------------------------------------------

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

pub fn py_counter_repr(counter: &J) -> String {
    let mut parts = Vec::new();
    if let Some(J::Obj(members)) = Some(counter) {
        for (k, v) in members {
            let value = match v {
                J::Int(i) => i.to_string(),
                J::UInt(u) => u.to_string(),
                J::Float(f) => crate::tools::measurement_util::py_float_repr(*f),
                _ => v.py_repr(),
            };
            parts.push(format!("'{k}': {value}"));
        }
    }
    format!("{{{}}}", parts.join(", "))
}

fn duplicate_entry(
    config: &GeneratorConfig,
    cand_index: usize,
    obj_sha: &str,
    base_sha: &str,
    prior: &PriorDigests,
    meta: &J,
) -> J {
    let prior_kinds: Vec<String> = prior
        .sources
        .get(obj_sha)
        .map(|set| set.iter().cloned().collect())
        .unwrap_or_default();
    let kind = if obj_sha == base_sha {
        "original".to_string()
    } else {
        match config.prior_mode {
            PriorMode::None => "previously-selected-or-known".to_string(),
            PriorMode::Single655 => {
                if prior.union.contains(obj_sha) {
                    "prior-xcii655".to_string()
                } else {
                    "previously-selected-this-run".to_string()
                }
            }
            PriorMode::CmaddMulti => {
                if prior_kinds.is_empty() {
                    "previously-selected-this-run".to_string()
                } else if prior_kinds.iter().any(|k| k == "prior-xcii655") {
                    "prior-xcii655".to_string()
                } else {
                    prior_kinds[0].clone()
                }
            }
            PriorMode::MaddMulti => {
                if prior_kinds.is_empty() {
                    "previously-selected-this-run".to_string()
                } else {
                    "prior-manifest".to_string()
                }
            }
        }
    };
    let mut members: Vec<(String, J)> = vec![
        ("candidate_index".to_string(), J::uint(cand_index as u64)),
        ("object_sha256".to_string(), J::str(obj_sha)),
        ("kind".to_string(), J::str(kind)),
    ];
    if matches!(
        (config.kind, config.prior_mode),
        (GenKind::Cmadd, PriorMode::CmaddMulti) | (GenKind::Madd, PriorMode::MaddMulti)
    ) {
        members.push((
            "prior_manifest_kinds".to_string(),
            J::arr(prior_kinds.iter().map(|k| J::str(k.clone())).collect()),
        ));
    }
    members.push(("meta".to_string(), meta.clone()));
    J::obj(members)
}

pub fn process_operator(
    config: &GeneratorConfig,
    paths: &Paths,
    name: &str,
    description: &str,
    specs: &[J],
    target: Option<usize>,
    base_items: &[Instruction],
    base_obj_sig: &J,
    base_source_sig: &J,
    global_seen: &mut BTreeSet<String>,
    base_text_size: u64,
    base_ret: u64,
    prior: &PriorDigests,
) -> GResult<J> {
    let mut variants: Vec<J> = Vec::new();
    let mut duplicates: Vec<J> = Vec::new();
    let mut assemble_failures: Vec<J> = Vec::new();
    let mut source_checks_failures: Vec<J> = Vec::new();
    let mut layout_failures: Vec<J> = Vec::new();
    let mut control_flow_failures: Vec<J> = Vec::new();
    let mut attempted = 0usize;
    let mut consumed = 0usize;
    let base_obj_sha = base_obj_sig
        .get("sha256")
        .and_then(J::as_str)
        .unwrap_or("")
        .to_string();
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
        let source = spec.get("source").and_then(J::as_str).unwrap_or("");
        let meta = spec.get("meta").cloned().unwrap_or(J::Null);
        fs::write(&src_path, source)?;

        let (ok, err) = gv::assemble(&src_path, &obj_path, &paths.include);
        if !ok {
            assemble_failures.push(J::obj(vec![
                ("candidate_index", J::uint(cand_index as u64)),
                ("error", J::str(err.trim())),
                ("meta", meta.clone()),
            ]));
            continue;
        }
        let obj_sha = sha256_file(&obj_path)?;
        if global_seen.contains(&obj_sha) {
            duplicates.push(duplicate_entry(
                config,
                cand_index,
                &obj_sha,
                &base_obj_sha,
                prior,
                &meta,
            ));
            continue;
        }

        let source_check = (|| -> GResult<(J, J, std::collections::BTreeSet<String>, std::collections::BTreeSet<String>)> {
            let clean_text = preprocess_clean(paths, &src_path)?;
            let var_items = am::parse(&clean_text);
            let var_source_sig = source_control_signature(&var_items);
            let (base_labels, base_targets) = base_labels_targets.clone();
            let (var_labels, var_targets) = gv::labels_and_targets(&var_items);
            Ok((var_source_sig, J::Null, var_labels, var_targets))
        })();
        let (var_source_sig, _, var_labels, var_targets) = match source_check {
            Ok(value) => value,
            Err(error) => {
                let message = match error {
                    GenError::Die(m) | GenError::Runtime(m) => m,
                };
                source_checks_failures.push(J::obj(vec![
                    ("candidate_index", J::uint(cand_index as u64)),
                    ("error", J::str(message)),
                    ("meta", meta.clone()),
                ]));
                continue;
            }
        };
        let (base_labels, base_targets) = base_labels_targets.clone();
        if var_labels != base_labels
            || var_targets != base_targets
            || var_source_sig != *base_source_sig
        {
            source_checks_failures.push(J::obj(vec![
                ("candidate_index", J::uint(cand_index as u64)),
                ("error", J::str("labels-targets-or-control-changed")),
                ("meta", meta.clone()),
            ]));
            continue;
        }

        let layout = match derive_layout(config.kind, &obj_path) {
            Ok(value) => value,
            Err(error) => {
                let message = match error {
                    GenError::Die(m) | GenError::Runtime(m) => m,
                };
                layout_failures.push(J::obj(vec![
                    ("candidate_index", J::uint(cand_index as u64)),
                    ("error", J::str(message)),
                    ("meta", meta.clone()),
                ]));
                continue;
            }
        };

        let var_obj_sig = match object_control_signature(&obj_path) {
            Ok(value) => value,
            Err(error) => {
                let message = match error {
                    GenError::Die(m) | GenError::Runtime(m) => m,
                };
                control_flow_failures.push(J::obj(vec![
                    ("candidate_index", J::uint(cand_index as u64)),
                    ("error", J::str(message)),
                    ("meta", meta.clone()),
                ]));
                continue;
            }
        };
        if var_obj_sig.get("labels") != base_obj_sig.get("labels")
            || var_obj_sig.get("edges") != base_obj_sig.get("edges")
        {
            control_flow_failures.push(J::obj(vec![
                ("candidate_index", J::uint(cand_index as u64)),
                ("error", J::str("object-labels-or-control-flow-changed")),
                ("meta", meta.clone()),
            ]));
            continue;
        }

        global_seen.insert(obj_sha.clone());
        let staged_obj = paths.s2n_obj_dir.join(format!(
            "bignum_{}_{}_{}_{:03}.o",
            config.op_name, config.tag, name, index
        ));
        let obj_bytes = fs::read(&obj_path)?;
        fs::write(&staged_obj, &obj_bytes)?;
        let query_path = paths.query_dir.join(format!("{name}_{index:03}.query"));
        let frozen_text = fs::read_to_string(&paths.frozen_query)?;
        let gen_query_text =
            generate_query(config.kind, &frozen_text, layout.span, layout.exit_label)?;
        fs::write(&query_path, &gen_query_text)?;

        let answer_path = paths.ans_dir.join(format!("{name}_{index:03}.answer"));
        let (cmd, rc, out, err) = match config.kind {
            GenKind::Cmadd => {
                run_emitter_cmadd(config, paths, &staged_obj, &query_path, &answer_path)
            }
            GenKind::Madd => run_emitter_capped(
                config,
                paths,
                &resolve_path(&staged_obj),
                &resolve_path(&query_path),
                &resolve_path(&answer_path),
            ),
        };
        let log_suffix = match config.kind {
            GenKind::Cmadd => "generated",
            GenKind::Madd => "answer",
        };
        let out_log = paths
            .log_dir
            .join(format!("{name}_{index:03}.{log_suffix}.out"));
        let err_log = paths
            .log_dir
            .join(format!("{name}_{index:03}.{log_suffix}.err"));
        fs::write(&out_log, &out)?;
        fs::write(&err_log, &err)?;
        let route_lines: Vec<J> = out
            .lines()
            .filter(|line| line.starts_with("ROUTE_REASON"))
            .map(J::str)
            .collect();
        let wrote = out
            .lines()
            .find(|line| line.starts_with("wrote "))
            .map(J::str)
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
            J::str(classify_refusal(config.kind, &err))
        };
        let refusal_text = if rc == 0 { J::Null } else { J::str(err.trim()) };
        let cap_line = err
            .lines()
            .find(|line| line.starts_with("cap.sh:"))
            .map(J::str)
            .unwrap_or(J::Null);
        let object_bytes = fs::metadata(&staged_obj)?.len();

        let mut entry_members: Vec<(String, J)> = vec![
            ("operator".into(), J::str(name)),
            ("index".into(), J::uint(index as u64)),
            ("candidate_index".into(), J::uint(cand_index as u64)),
            ("attempt".into(), J::uint((attempted - 1) as u64)),
            ("source".into(), J::str(paths.rel(&src_path))),
            ("source_sha256".into(), J::str(sha256_file(&src_path)?)),
            ("local_object".into(), J::str(paths.rel(&obj_path))),
            ("object".into(), J::str(paths.rel(&staged_obj))),
            ("object_sha256".into(), J::str(&obj_sha)),
            ("object_bytes".into(), J::uint(object_bytes)),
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
            (
                "derived_exit_label".into(),
                J::str(format!("0x{:x}", layout.exit_label)),
            ),
            (
                "layout_changed".into(),
                J::bool(!(layout.text_size == base_text_size && layout.ret_stripped == base_ret)),
            ),
            ("generated_query".into(), J::str(paths.rel(&query_path))),
            (
                "generated_query_sha256".into(),
                J::str(sha256_file(&query_path)?),
            ),
            (
                "generated_query_equals_frozen".into(),
                J::bool(gen_query_text == frozen_text),
            ),
        ];
        match config.kind {
            GenKind::Cmadd => {
                entry_members.push((
                    "emitter_command".into(),
                    rendered_emitter_command(&paths.repo, &cmd),
                ));
                entry_members.push(("emitter_rc".into(), J::int(rc as i64)));
            }
            GenKind::Madd => {
                entry_members.push((
                    "emitter_command".into(),
                    J::arr(cmd.iter().map(|c| J::str(c.clone())).collect()),
                ));
                entry_members.push(("emitter_rc".into(), J::int(rc as i64)));
                entry_members.push(("emitter_cap_line".into(), cap_line));
            }
        }
        entry_members.extend(vec![
            ("emitter_stdout".into(), J::str(paths.rel(&out_log))),
            ("emitter_stderr".into(), J::str(paths.rel(&err_log))),
            ("route_lines".into(), J::arr(route_lines)),
            ("wrote".into(), wrote),
            (
                "answer".into(),
                if rc == 0 {
                    J::str(paths.rel(&answer_path))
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
        let entry = J::obj(entry_members);
        variants.push(entry);

        let status = if rc == 0 {
            "emitted".to_string()
        } else {
            classify_refusal(config.kind, &err).to_string()
        };
        println!(
            "[{name}] variant {index:03} (cand {cand_index:03}): ret=0x{:x} span=0x{:x} exit=0x{:x} object={} {status}",
            layout.ret_stripped,
            layout.span,
            layout.exit_label,
            &obj_sha[..obj_sha.len().min(12)]
        );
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
        .filter(|v| v.get("emitter_rc").and_then(J::as_i64) == Some(0))
        .collect();
    let refused: Vec<&J> = variants
        .iter()
        .filter(|v| v.get("emitter_rc").and_then(J::as_i64) != Some(0))
        .collect();
    let mut refusal_counts: Vec<(String, i64)> = Vec::new();
    for v in &refused {
        let key = v.get("refusal_class").and_then(J::as_str).unwrap_or("none");
        insert_counter(&mut refusal_counts, key);
    }
    let mut answer_hashes: Vec<(String, Vec<i64>)> = Vec::new();
    for v in &emitted {
        let hash = v
            .get("answer_sha256")
            .and_then(J::as_str)
            .unwrap_or("")
            .to_string();
        let index = v.get("index").and_then(J::as_i64).unwrap_or(0);
        if let Some((_, indices)) = answer_hashes.iter_mut().find(|(h, _)| *h == hash) {
            indices.push(index);
        } else {
            answer_hashes.push((hash, vec![index]));
        }
    }
    let duplicate_answers: Vec<(String, J)> = answer_hashes
        .iter()
        .filter(|(_, idx)| idx.len() > 1)
        .map(|(h, idx)| {
            (
                h.clone(),
                J::arr(idx.iter().map(|i| J::uint(*i as u64)).collect()),
            )
        })
        .collect();
    let percent = if variants.is_empty() {
        0.0
    } else {
        py_round(100.0 * emitted.len() as f64 / variants.len() as f64, 2)
    };
    Ok(J::obj(vec![
        ("description", J::str(description)),
        (
            "target",
            target.map(|t| J::uint(t as u64)).unwrap_or(J::Null),
        ),
        ("candidates_generated", J::uint(specs.len() as u64)),
        ("candidates_consumed", J::uint(consumed as u64)),
        ("attempts", J::uint(attempted as u64)),
        (
            "assembled_ok",
            J::uint((attempted - assemble_failures.len()) as u64),
        ),
        ("distinct_selected", J::uint(variants.len() as u64)),
        (
            "skipped_total",
            J::uint(
                (duplicates.len()
                    + assemble_failures.len()
                    + source_checks_failures.len()
                    + layout_failures.len()
                    + control_flow_failures.len()) as u64,
            ),
        ),
        ("duplicates_skipped", J::arr(duplicates)),
        ("assemble_failures", J::arr(assemble_failures)),
        ("source_checks_failures", J::arr(source_checks_failures)),
        ("layout_failures", J::arr(layout_failures)),
        ("control_flow_failures", J::arr(control_flow_failures)),
        ("emitted", J::uint(emitted.len() as u64)),
        ("refused", J::uint(refused.len() as u64)),
        (
            "emission_pass_rate",
            J::obj(vec![
                (
                    "emitted_over_total",
                    J::str(format!("{}/{}", emitted.len(), variants.len())),
                ),
                ("percent", J::Float(percent)),
            ]),
        ),
        ("refusal_class_counts", counter_json(&refusal_counts)),
        (
            "distinct_answer_hashes",
            J::uint(answer_hashes.len() as u64),
        ),
        ("duplicate_answer_groups", J::obj(duplicate_answers)),
        ("variants", J::arr(variants)),
    ]))
}

// ---------------------------------------------------------------------------
// CLI
// ---------------------------------------------------------------------------

fn env_int(name: &str, default: i64) -> GResult<i64> {
    match std::env::var(name) {
        Ok(value) => value
            .trim()
            .parse::<i64>()
            .map_err(|_| GenError::Runtime(format!("invalid integer in {name}: {value}"))),
        Err(_) => Ok(default),
    }
}

pub struct Args {
    pub seed_register: i64,
    pub seed_reorder: i64,
    pub seed_substitution: i64,
    pub out_root: Option<String>,
    pub manifest: Option<String>,
    pub help: bool,
}

pub fn parse_args(config: &GeneratorConfig, argv: &[String]) -> GResult<Args> {
    let mut args = Args {
        seed_register: match config.seed_register {
            Some(default) => env_int("TEKMERION_SEED_REGISTER", default)?,
            None => 0,
        },
        seed_reorder: env_int("TEKMERION_SEED_REORDER", config.seed_reorder)?,
        seed_substitution: match config.seed_substitution {
            Some(default) => env_int("TEKMERION_SEED_SUBSTITUTION", default)?,
            None => 0,
        },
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
        let mut take_value = |i: &mut usize| -> GResult<String> {
            if let Some(value) = inline.clone() {
                return Ok(value);
            }
            *i += 1;
            if *i >= argv.len() {
                return Err(GenError::Runtime(format!(
                    "argument {}: expected one argument",
                    flag
                )));
            }
            Ok(argv[*i].clone())
        };
        match flag {
            "-h" | "--help" => args.help = true,
            "--seed-register" if config.seed_register.is_some() => {
                let value = take_value(&mut i)?;
                args.seed_register = value
                    .parse::<i64>()
                    .map_err(|_| GenError::Runtime(format!("invalid int value: '{value}'")))?;
            }
            "--seed-reorder" => {
                let value = take_value(&mut i)?;
                args.seed_reorder = value
                    .parse::<i64>()
                    .map_err(|_| GenError::Runtime(format!("invalid int value: '{value}'")))?;
            }
            "--seed-substitution" if config.seed_substitution.is_some() => {
                let value = take_value(&mut i)?;
                args.seed_substitution = value
                    .parse::<i64>()
                    .map_err(|_| GenError::Runtime(format!("invalid int value: '{value}'")))?;
            }
            "--out-root" => args.out_root = Some(take_value(&mut i)?),
            "--manifest" => args.manifest = Some(take_value(&mut i)?),
            other => {
                return Err(GenError::Runtime(format!(
                    "unrecognized arguments: {other}"
                )));
            }
        }
        i += 1;
    }
    Ok(args)
}

fn ensure_dirs(config: &GeneratorConfig, paths: &Paths) -> GResult<()> {
    for directory in [
        &paths.src_dir,
        &paths.obj_dir,
        &paths.ans_dir,
        &paths.log_dir,
        &paths.query_dir,
        &paths.pre_dir,
        &paths.s2n_obj_dir,
    ] {
        fs::create_dir_all(directory)?;
    }
    if let Some(parent) = paths.manifest.parent() {
        fs::create_dir_all(parent)?;
    }
    if config.kind == GenKind::Madd {
        if let Some(parent) = paths.ledger.parent() {
            fs::create_dir_all(parent)?;
        }
    }
    Ok(())
}

fn matches_glob_name(name: &str, pattern: &str) -> bool {
    // Only the simple `prefix*suffix` globs used by the prototypes.
    if let Some((prefix, suffix)) = pattern.split_once('*') {
        name.starts_with(prefix) && name.ends_with(suffix)
    } else {
        name == pattern
    }
}

fn clean_stale(config: &GeneratorConfig, paths: &Paths) {
    let s2n_prefix = match config.kind {
        GenKind::Cmadd => format!("bignum_cmadd_{}_", config.tag),
        GenKind::Madd => format!("bignum_madd_{}_schedule_reordering_", config.tag),
    };
    if let Ok(entries) = fs::read_dir(&paths.s2n_obj_dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_file() {
                let name = entry.file_name().to_string_lossy().into_owned();
                let suffix = match config.kind {
                    GenKind::Cmadd => format!("{s2n_prefix}"),
                    GenKind::Madd => format!("{s2n_prefix}"),
                };
                if name.starts_with(&suffix) && name.ends_with(".o") {
                    let _ = fs::remove_file(&path);
                }
            }
        }
    }
    for (directory, pattern) in [
        (&paths.src_dir, "*.S"),
        (&paths.obj_dir, "*.o"),
        (&paths.ans_dir, "*.answer"),
        (&paths.log_dir, "*"),
        (&paths.query_dir, "*.query"),
        (&paths.pre_dir, "*"),
    ] {
        if let Ok(entries) = fs::read_dir(directory) {
            for entry in entries.flatten() {
                let path = entry.path();
                if path.is_file() {
                    let name = entry.file_name().to_string_lossy().into_owned();
                    if matches_glob_name(&name, pattern) {
                        let _ = fs::remove_file(&path);
                    }
                }
            }
        }
    }
}

fn provenance_item(key: &str, value: String) -> (String, J) {
    (key.to_string(), J::str(value))
}

pub fn run_cli(config: &GeneratorConfig, argv: &[String], root: &Path) -> i32 {
    match run_cli_inner(config, argv, root) {
        Ok(code) => code,
        Err(GenError::Die(message)) => {
            eprintln!(
                "{}: {message} (refusing; nothing is fetched)",
                config.tool_name
            );
            2
        }
        Err(GenError::Runtime(message)) => {
            eprintln!("{message}");
            1
        }
    }
}

fn run_cli_inner(config: &GeneratorConfig, argv: &[String], root: &Path) -> GResult<i32> {
    let args = parse_args(config, argv)?;
    if args.help {
        match config.kind {
            GenKind::Cmadd => println!(
                "usage: generate_cmadd_variants.py [-h] [--seed-register SEED_REGISTER] [--seed-reorder SEED_REORDER] [--seed-substitution SEED_SUBSTITUTION] [--out-root OUT_ROOT] [--manifest MANIFEST]"
            ),
            GenKind::Madd => println!(
                "usage: generate_madd_variants.py [-h] [--seed-reorder SEED_REORDER] [--out-root OUT_ROOT] [--manifest MANIFEST]"
            ),
        }
        return Ok(0);
    }
    let mut paths = Paths::new(config, root);
    paths.configure(args.out_root.as_deref(), args.manifest.as_deref());

    if config.kind == GenKind::Madd {
        if args.seed_reorder != config.seed_reorder {
            return die(format!(
                "seed {} differs from the fixed fresh seed {}",
                args.seed_reorder, config.seed_reorder
            ));
        }
        let in_madd = config.prior_madd_seeds.contains(&args.seed_reorder);
        let in_cmadd = config.prior_cmadd_seeds.contains(&args.seed_reorder);
        if in_madd || in_cmadd {
            return die(format!("seed {} is not fresh", args.seed_reorder));
        }
    }

    check_inputs(config, &paths)?;
    ensure_dirs(config, &paths)?;
    clean_stale(config, &paths);

    let freeze_before = verify_frozen(config, &paths)?;
    let src_sha = sha256_file(&paths.original_src)?;
    let obj_sha = sha256_file(&paths.original_obj)?;
    let query_sha = sha256_file(&paths.frozen_query)?;
    match config.kind {
        GenKind::Cmadd => {
            if src_sha != config.expected_original_src_sha256 {
                return die("original bignum_cmadd.S sha256 differs from the brief");
            }
            if obj_sha != config.expected_original_obj_sha256 {
                return die("original bignum_cmadd.o sha256 differs from the brief");
            }
            if query_sha != config.expected_frozen_query_sha256 {
                return die("frozen cmadd statement sha256 differs from the brief");
            }
        }
        GenKind::Madd => {
            if src_sha != config.expected_original_src_sha256 {
                return die("original bignum_madd.S sha256 differs from the brief");
            }
            if obj_sha != config.expected_original_obj_sha256 {
                return die("original bignum_madd.o sha256 differs from the brief");
            }
            if query_sha != config.expected_frozen_query_sha256 {
                return die("frozen madd statement sha256 differs from the brief");
            }
        }
    }

    let original_text = fs::read_to_string(&paths.original_src)?;
    let frozen_text = fs::read_to_string(&paths.frozen_query)?;
    let original_obj_sha = obj_sha;

    let base_layout = derive_layout(config.kind, &paths.original_obj)?;
    let (frozen_span, frozen_exit) = parse_frozen_layout(config.kind, &frozen_text)?;
    if base_layout.ret_full != config.expected_ret_full
        || base_layout.ret_stripped != config.expected_ret_stripped
    {
        return die(format!(
            "unexpected original ret offsets: {{'ret_full': {}, 'ret_stripped': {}, 'text_size': {}, 'span': {}, 'exit_label': {}}}",
            base_layout.ret_full,
            base_layout.ret_stripped,
            base_layout.text_size,
            base_layout.span,
            base_layout.exit_label
        ));
    }
    if frozen_span != base_layout.span || frozen_exit != base_layout.exit_label {
        return die(format!(
            "original layout does not match frozen query: object=({:#x},{:#x}) query=({:#x},{:#x})",
            base_layout.span, base_layout.exit_label, frozen_span, frozen_exit
        ));
    }
    if generate_query(config.kind, &frozen_text, frozen_span, frozen_exit)? != frozen_text {
        return die("generated original query is not byte-identical to the frozen query");
    }
    if base_layout.text_size - config.endbr64_bytes != frozen_span {
        return die("original .text size minus endbr64 does not equal the frozen span");
    }

    let pre = Command::new(GCC)
        .arg("-E")
        .arg(format!("-I{}", paths.include.display()))
        .arg(&paths.original_src)
        .output()
        .map_err(|e| GenError::Runtime(format!("{e}")))?;
    if !pre.status.success() {
        return die(format!(
            "preprocessing failed: {}",
            String::from_utf8_lossy(&pre.stderr)
        ));
    }
    let plain_text = am::clean_preprocessed(&String::from_utf8_lossy(&pre.stdout));
    let plain_path = paths.pre_dir.join("original.clean.S");
    fs::write(&plain_path, &plain_text)?;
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
    base_obj_sig.insert("sha256", J::str(original_obj_sha.clone()));

    let baseline_answer = paths.ans_dir.join("original.answer");
    let (base_cmd, base_rc, base_out, base_err) = match config.kind {
        GenKind::Cmadd => run_emitter_cmadd(
            config,
            &paths,
            &paths.original_obj,
            &paths.frozen_query,
            &baseline_answer,
        ),
        GenKind::Madd => run_emitter_capped(
            config,
            &paths,
            &resolve_path(&paths.original_obj),
            &resolve_path(&paths.frozen_query),
            &resolve_path(&baseline_answer),
        ),
    };
    fs::write(paths.log_dir.join("original.out"), &base_out)?;
    fs::write(paths.log_dir.join("original.err"), &base_err)?;
    if base_rc != 0 {
        return die(format!(
            "baseline emitter failed rc={base_rc}: {}",
            base_err.trim()
        ));
    }
    let base_answer_sha = sha256_file(&baseline_answer)?;
    let base_answer_bytes = fs::metadata(&baseline_answer)?.len();
    if base_answer_sha != config.expected_baseline_answer_sha256 {
        return die(format!(
            "baseline answer sha256 {base_answer_sha} differs from sealed original {}",
            config.expected_baseline_answer_sha256
        ));
    }
    if base_answer_bytes != config.expected_baseline_answer_bytes {
        return die(format!(
            "baseline answer bytes {base_answer_bytes} differ from sealed original {}",
            config.expected_baseline_answer_bytes
        ));
    }

    let prior = load_prior(config, &paths)?;
    let mut global_seen: BTreeSet<String> = prior.union.clone();
    global_seen.insert(original_obj_sha.clone());

    let mut operators: Vec<(String, J)> = Vec::new();
    let mut all_variants: Vec<J> = Vec::new();
    let reorder_specs = schedule_reordering_specs(
        config,
        &plain_text,
        args.seed_reorder,
        config.reorder_window,
        config.reorder_candidate_target,
    );

    match config.kind {
        GenKind::Cmadd => {
            let register_specs = register_permutation_specs(&original_text, args.seed_register)?;
            let subst_items = am::parse(&plain_text);
            let subst_sites = am::substitution_sites(&subst_items);
            let subst_specs = instruction_substitution_specs(&plain_text, args.seed_substitution);
            println!(
                "register_permutation: {} non-identity permutations",
                register_specs.len()
            );
            println!(
                "schedule_reordering: {} candidates (seed={}, window={}, target={})",
                reorder_specs.len(),
                args.seed_reorder,
                config.reorder_window,
                config.reorder_target
            );
            println!(
                "instruction_substitution: {} sound site(s), {} candidate(s)",
                subst_sites.len(),
                subst_specs.len()
            );
            let register_block = process_operator(
                config,
                &paths,
                "register_permutation",
                config.register_description,
                &register_specs,
                None,
                &base_items,
                &base_obj_sig,
                &base_source_sig,
                &mut global_seen,
                base_layout.text_size,
                base_layout.ret_stripped,
                &prior,
            )?;
            operators.push(("register_permutation".into(), register_block));
            let schedule_block = process_operator(
                config,
                &paths,
                "schedule_reordering",
                config.reorder_description,
                &reorder_specs,
                Some(config.reorder_target),
                &base_items,
                &base_obj_sig,
                &base_source_sig,
                &mut global_seen,
                base_layout.text_size,
                base_layout.ret_stripped,
                &prior,
            )?;
            operators.push(("schedule_reordering".into(), schedule_block));
            let subst_block = process_operator(
                config,
                &paths,
                "instruction_substitution",
                config.substitution_description,
                &subst_specs,
                None,
                &base_items,
                &base_obj_sig,
                &base_source_sig,
                &mut global_seen,
                base_layout.text_size,
                base_layout.ret_stripped,
                &prior,
            )?;
            operators.push(("instruction_substitution".into(), subst_block));
            for (_, block) in &operators {
                if let Some(J::Arr(items)) = block.get("variants") {
                    all_variants.extend(items.iter().cloned());
                }
            }
        }
        GenKind::Madd => {
            println!(
                "schedule_reordering: {} candidates (seed={}, window={}, target={})",
                reorder_specs.len(),
                args.seed_reorder,
                config.reorder_window,
                config.reorder_target
            );
            let schedule_block = process_operator(
                config,
                &paths,
                "schedule_reordering",
                config.reorder_description,
                &reorder_specs,
                Some(config.reorder_target),
                &base_items,
                &base_obj_sig,
                &base_source_sig,
                &mut global_seen,
                base_layout.text_size,
                base_layout.ret_stripped,
                &prior,
            )?;
            if let Some(J::Arr(items)) = schedule_block.get("variants") {
                all_variants.extend(items.iter().cloned());
            }
            operators.push(("schedule_reordering".into(), schedule_block));
        }
    }

    let freeze_after = verify_frozen(config, &paths)?;
    let freeze_identical = FreezeRecord::freeze_identical(&freeze_before, &freeze_after);
    if !freeze_identical {
        return die("live freeze changed during generation");
    }
    if config.kind == GenKind::Cmadd && freeze_before.git_revision != freeze_after.git_revision {
        return die("git revision changed during generation");
    }

    let all_digests: Vec<String> = all_variants
        .iter()
        .filter_map(|v| {
            v.get("object_sha256")
                .and_then(J::as_str)
                .map(str::to_string)
        })
        .collect();
    let mut digest_counts: Vec<(String, usize)> = Vec::new();
    for digest in &all_digests {
        if let Some((_, count)) = digest_counts.iter_mut().find(|(d, _)| d == digest) {
            *count += 1;
        } else {
            digest_counts.push((digest.clone(), 1));
        }
    }
    let repeated: Vec<(String, usize)> = digest_counts
        .iter()
        .filter(|(_, n)| *n > 1)
        .cloned()
        .collect();
    if !repeated.is_empty() {
        let repr = format!(
            "{{{}}}",
            repeated
                .iter()
                .map(|(d, n)| format!("'{d}': {n}"))
                .collect::<Vec<_>>()
                .join(", ")
        );
        return die(format!(
            "duplicate object digests across selected variants: {repr}"
        ));
    }
    if all_digests.contains(&original_obj_sha) {
        return die("a mutated variant object equals the original object digest");
    }

    // Build manifest exactly in prototype key order.
    // Python HERE is the experiment script; derive its repo-relative path from
    // the manifest directory (both live under the experiment directory).
    let generator_rel = Path::new(config.default_manifest_rel)
        .with_file_name(match config.kind {
            GenKind::Cmadd => "generate_cmadd_variants.py",
            GenKind::Madd => "generate_madd_variants.py",
        })
        .to_string_lossy()
        .replace('\\', "/");
    let generator_abs = paths.repo.join(&generator_rel);

    let seeds_json = match config.kind {
        GenKind::Cmadd => J::obj(vec![
            ("register_permutation", J::int(args.seed_register)),
            ("schedule_reordering", J::int(args.seed_reorder)),
            ("instruction_substitution", J::int(args.seed_substitution)),
            ("reorder_window", J::uint(config.reorder_window as u64)),
            ("fresh_seed_note", J::str(config.fresh_seed_note)),
        ]),
        GenKind::Madd => J::obj(vec![
            ("schedule_reordering", J::int(args.seed_reorder)),
            ("reorder_window", J::uint(config.reorder_window as u64)),
            ("fresh_seed_note", J::str(config.fresh_seed_note)),
            (
                "prior_madd_seeds",
                J::arr(config.prior_madd_seeds.iter().map(|v| J::int(*v)).collect()),
            ),
            (
                "prior_cmadd_seeds",
                J::arr(
                    config
                        .prior_cmadd_seeds
                        .iter()
                        .map(|v| J::int(*v))
                        .collect(),
                ),
            ),
        ]),
    };

    let mut manifest_members: Vec<(String, J)> = Vec::new();
    match config.kind {
        GenKind::Cmadd => {
            manifest_members.push(("experiment".into(), J::str(config.experiment)));
            manifest_members.push(("task".into(), J::str(config.manifest_task)));
            manifest_members.push(("generator".into(), J::str(&generator_rel)));
            manifest_members.push((
                "generator_sha256".into(),
                J::str(sha256_file(&generator_abs)?),
            ));
            manifest_members.push((
                "operators_order".into(),
                J::arr(vec![
                    J::str("register_permutation"),
                    J::str("schedule_reordering"),
                    J::str("instruction_substitution"),
                ]),
            ));
            manifest_members.push(("seeds".into(), seeds_json));
            manifest_members.push((
                "targets".into(),
                J::obj(vec![
                    (
                        "register_permutation",
                        J::str("all 5 non-identity permutations"),
                    ),
                    ("schedule_reordering", J::uint(config.reorder_target as u64)),
                    (
                        "instruction_substitution",
                        J::str("all sound substitutions"),
                    ),
                ]),
            ));
            manifest_members.push((
                "fixed_abi".into(),
                J::obj(vec![
                    ("p", J::str("rdi")),
                    ("z", J::str("rsi")),
                    ("c", J::str("r9")),
                    ("n", J::str("rcx")),
                    ("x", J::str("r8")),
                ]),
            ));
            manifest_members.push((
                "free_roles".into(),
                J::obj(vec![
                    (
                        "roles",
                        J::arr(FREE_ROLES.iter().map(|r| J::str(*r)).collect()),
                    ),
                    (
                        "original_registers",
                        J::obj(vec![
                            ("i", J::str("r10")),
                            ("h", J::str("r11")),
                            ("r", J::str("rbx")),
                        ]),
                    ),
                    (
                        "register_pool",
                        J::arr(FREE_REGS.iter().map(|r| J::str(*r)).collect()),
                    ),
                    (
                        "aliases_32bit",
                        J::obj(vec![
                            ("r10", J::str("r10d")),
                            ("r11", J::str("r11d")),
                            ("rbx", J::str("ebx")),
                        ]),
                    ),
                ]),
            ));
        }
        GenKind::Madd => {
            manifest_members.push(("experiment".into(), J::str(config.experiment)));
            manifest_members.push(("task".into(), J::str(config.manifest_task)));
            manifest_members.push(("generator".into(), J::str(&generator_rel)));
            manifest_members.push((
                "generator_sha256".into(),
                J::str(sha256_file(&generator_abs)?),
            ));
            manifest_members.push((
                "operators_order".into(),
                J::arr(vec![J::str("schedule_reordering")]),
            ));
            manifest_members.push(("seeds".into(), seeds_json));
            manifest_members.push((
                "targets".into(),
                J::obj(vec![
                    ("schedule_reordering", J::uint(config.reorder_target as u64)),
                    (
                        "schedule_reordering_candidate_budget",
                        J::uint(config.reorder_candidate_target as u64),
                    ),
                ]),
            ));
        }
    }

    let mut provenance: Vec<(String, J)> = vec![
        provenance_item("original_source", paths.rel(&paths.original_src)),
        provenance_item("original_source_sha256", sha256_file(&paths.original_src)?),
        provenance_item("original_object", paths.rel(&paths.original_obj)),
        provenance_item("original_object_sha256", original_obj_sha.clone()),
        provenance_item("frozen_query", paths.rel(&paths.frozen_query)),
        provenance_item("frozen_query_sha256", sha256_file(&paths.frozen_query)?),
        provenance_item("include_dir", paths.rel(&paths.include)),
        provenance_item("emitter", paths.rel(&paths.emit)),
        provenance_item("emitter_sha256", sha256_file(&paths.emit)?),
        (
            "emitter_bytes".into(),
            J::uint(fs::metadata(&paths.emit)?.len()),
        ),
    ];
    match config.kind {
        GenKind::Cmadd => {
            provenance.push(provenance_item(
                "emit_x86_cli",
                format!("emit_x86 --task {} --query <query> --object <object> --mode answer --out <out>", config.task),
            ));
            provenance.push(provenance_item(
                "emitter_cli_note",
                config.emitter_cli_note.to_string(),
            ));
        }
        GenKind::Madd => {
            provenance.push(provenance_item(
                "emitter_cli",
                format!("emit_x86 --task {} --query <query> --object <object> --mode answer --out <out>", config.task),
            ));
            provenance.push(provenance_item(
                "emitter_capped_via",
                format!(
                    "tools/cap.sh --timeout {} {}",
                    config.emit_timeout, config.cap
                ),
            ));
            provenance.push(provenance_item(
                "emitter_cap_ledger",
                paths.rel(&paths.ledger),
            ));
        }
    }
    provenance.push(provenance_item(
        "preprocessed_plain",
        paths.rel(&plain_path),
    ));
    provenance.push(provenance_item(
        "preprocessed_sha256",
        sha256_file(&plain_path)?,
    ));
    provenance.push((
        "preprocessed_assembles_byte_identical".into(),
        J::bool(true),
    ));
    manifest_members.push(("provenance".into(), J::obj(provenance)));
    manifest_members.push(("freeze_before".into(), freeze_before.to_json()));
    manifest_members.push(("freeze_after".into(), freeze_after.to_json()));
    manifest_members.push((
        "freeze_identical_before_after".into(),
        J::bool(freeze_identical),
    ));
    let mut layout_members: Vec<(String, J)> = vec![
        (
            "endbr64_bytes_stripped".into(),
            J::uint(config.endbr64_bytes),
        ),
        (
            "original_ret_full_offset".into(),
            J::str(format!("0x{:x}", base_layout.ret_full)),
        ),
        (
            "original_ret_stripped_offset".into(),
            J::str(format!("0x{:x}", base_layout.ret_stripped)),
        ),
        (
            "original_text_size".into(),
            J::str(format!("0x{:x}", base_layout.text_size)),
        ),
        ("span_delta".into(), J::str("span = ret_stripped + 1")),
        ("exit_delta".into(), J::str(config.layout_exit_delta)),
        ("frozen_span".into(), J::str(format!("0x{frozen_span:x}"))),
        ("frozen_exit".into(), J::str(format!("0x{frozen_exit:x}"))),
    ];
    if let Some(token) = config.layout_entry_token {
        layout_members.push(("entry_token_unchanged".into(), J::str(token)));
    }
    layout_members.push(("verified_on_original".into(), J::bool(true)));
    layout_members.push((
        "original_generated_query_equals_frozen".into(),
        J::bool(true),
    ));
    manifest_members.push(("layout_derivation".into(), J::obj(layout_members)));
    let base_cmd_json = match config.kind {
        GenKind::Cmadd => rendered_emitter_command(&paths.repo, &base_cmd),
        GenKind::Madd => J::arr(base_cmd.iter().map(|c| J::str(c.clone())).collect()),
    };
    manifest_members.push((
        "baseline_original".into(),
        J::obj(vec![
            ("object", J::str(paths.rel(&paths.original_obj))),
            ("object_sha256", J::str(original_obj_sha.clone())),
            ("query", J::str(paths.rel(&paths.frozen_query))),
            ("query_sha256", J::str(sha256_file(&paths.frozen_query)?)),
            ("emitter_command", base_cmd_json),
            ("rc", J::int(base_rc as i64)),
            ("answer", J::str(paths.rel(&baseline_answer))),
            ("answer_sha256", J::str(base_answer_sha)),
            ("answer_bytes", J::uint(base_answer_bytes)),
        ]),
    ));
    if config.kind == GenKind::Cmadd {
        // Recompute substitution sites deterministically for the manifest.
        let subst_items = am::parse(&plain_text);
        let subst_sites = am::substitution_sites(&subst_items);
        manifest_members.push((
            "substitution_sites".into(),
            J::arr(subst_sites.iter().map(am::site_metadata).collect()),
        ));
    }
    manifest_members.push((
        "operators".into(),
        J::obj(operators.iter().cloned().collect::<Vec<_>>()),
    ));

    // Dedupe block variants.
    let mut dedupe_members: Vec<(String, J)> = vec![(
        "global_initial_digest".into(),
        J::str(original_obj_sha.clone()),
    )];
    match config.prior_mode {
        PriorMode::None => {}
        PriorMode::Single655 => {
            let (_, rel_path) = config.prior_manifests[0];
            let path = paths.repo.join(rel_path);
            dedupe_members.push(("prior_manifest".into(), J::str(paths.rel(&path))));
            dedupe_members.push(("prior_manifest_sha256".into(), J::str(sha256_file(&path)?)));
            dedupe_members.push((
                "prior_digests_count".into(),
                J::uint(prior.union.len() as u64),
            ));
            dedupe_members.push((
                "prior_digests".into(),
                J::arr(prior.union.iter().map(|s| J::str(s.clone())).collect()),
            ));
        }
        PriorMode::CmaddMulti | PriorMode::MaddMulti => {
            let manifests: Vec<J> = config
                .prior_manifests
                .iter()
                .map(|(kind, rel_path)| {
                    let path = paths.repo.join(rel_path);
                    let count = prior
                        .per_manifest
                        .iter()
                        .find(|(k, _)| k == kind)
                        .map(|(_, d)| d.len())
                        .unwrap_or(0);
                    Ok(J::obj(vec![
                        ("kind", J::str(*kind)),
                        ("path", J::str(paths.rel(&path))),
                        ("sha256", J::str(sha256_file(&path)?)),
                        ("digests_count", J::uint(count as u64)),
                    ]))
                })
                .collect::<GResult<Vec<_>>>()?;
            dedupe_members.push(("prior_manifests".into(), J::arr(manifests)));
            dedupe_members.push((
                "prior_manifests_note".into(),
                J::str(config.prior_manifests_note),
            ));
            dedupe_members.push((
                "prior_digests_count".into(),
                J::uint(prior.union.len() as u64),
            ));
            let per: Vec<(String, J)> = config
                .prior_manifests
                .iter()
                .map(|(kind, _)| {
                    let digests = prior
                        .per_manifest
                        .iter()
                        .find(|(k, _)| k == kind)
                        .map(|(_, d)| d.clone())
                        .unwrap_or_default();
                    (
                        (*kind).to_string(),
                        J::arr(digests.iter().map(|s| J::str(s.clone())).collect()),
                    )
                })
                .collect();
            dedupe_members.push(("prior_digests_per_manifest".into(), J::obj(per)));
            dedupe_members.push((
                "prior_digests_union_count".into(),
                J::uint(prior.union.len() as u64),
            ));
            dedupe_members.push((
                "prior_digests".into(),
                J::arr(prior.union.iter().map(|s| J::str(s.clone())).collect()),
            ));
        }
    }
    dedupe_members.push(("total_selected".into(), J::uint(all_variants.len() as u64)));
    dedupe_members.push((
        "distinct_object_digests".into(),
        J::uint(digest_counts.len() as u64),
    ));
    dedupe_members.push(("all_distinct".into(), J::bool(repeated.is_empty())));
    dedupe_members.push((
        "original_not_in_variants".into(),
        J::bool(!all_digests.contains(&original_obj_sha)),
    ));
    if matches!(
        config.prior_mode,
        PriorMode::Single655 | PriorMode::CmaddMulti | PriorMode::MaddMulti
    ) {
        let overlap = all_digests
            .iter()
            .filter(|d| prior.union.contains(*d))
            .count();
        dedupe_members.push(("prior_overlap_selected".into(), J::uint(overlap as u64)));
    }
    let kinds: &[&str] = match config.prior_mode {
        PriorMode::None => &[],
        PriorMode::Single655 => &["original", "prior-xcii655", "previously-selected-this-run"],
        PriorMode::CmaddMulti => &[
            "original",
            "prior-xcii655",
            "prior-xcii664",
            "previously-selected-this-run",
        ],
        PriorMode::MaddMulti => &["original", "prior-manifest", "previously-selected-this-run"],
    };
    if !kinds.is_empty() {
        let mut by_kind: Vec<(String, J)> = Vec::new();
        for kind in kinds {
            let mut total = 0usize;
            for (_, block) in &operators {
                if let Some(J::Arr(dups)) = block.get("duplicates_skipped") {
                    for dup in dups {
                        if dup.get("kind").and_then(J::as_str) == Some(*kind) {
                            total += 1;
                        }
                    }
                }
            }
            by_kind.push(((*kind).to_string(), J::uint(total as u64)));
        }
        dedupe_members.push(("duplicates_skipped_by_kind".into(), J::obj(by_kind)));
    }
    manifest_members.push(("dedupe".into(), J::obj(dedupe_members)));
    manifest_members.push((
        "kernel_verdict".into(),
        J::str("NOT RUN here -- emission only; the sequential sealed kernel sweep is run by run_sweep.py"),
    ));

    let manifest = J::obj(manifest_members);
    if let Some(parent) = paths.manifest.parent() {
        fs::create_dir_all(parent)?;
    }
    let text = format!("{}\n", manifest.dumps_pretty(2, false, true));
    fs::write(&paths.manifest, text)?;

    println!();
    let operators_j = manifest.get("operators").cloned().unwrap_or(J::Null);
    let order: Vec<J> = manifest
        .get("operators_order")
        .and_then(J::as_arr)
        .map(|items| items.to_vec())
        .unwrap_or_default();
    for name_value in order {
        let name = name_value.as_str().unwrap_or("");
        let block = operators_j.get(name).cloned().unwrap_or(J::Null);
        let attempts = block.get("attempts").and_then(J::as_i64).unwrap_or(0);
        let generated = block
            .get("candidates_generated")
            .and_then(J::as_i64)
            .unwrap_or(0);
        let consumed = block
            .get("candidates_consumed")
            .and_then(J::as_i64)
            .unwrap_or(0);
        let selected = block
            .get("distinct_selected")
            .and_then(J::as_i64)
            .unwrap_or(0);
        let emitted = block.get("emitted").and_then(J::as_i64).unwrap_or(0);
        let refused = block.get("refused").and_then(J::as_i64).unwrap_or(0);
        let duplicates = block
            .get("duplicates_skipped")
            .and_then(J::as_arr)
            .map(|a| a.len())
            .unwrap_or(0);
        let skipped = block.get("skipped_total").and_then(J::as_i64).unwrap_or(0);
        let classes = block
            .get("refusal_class_counts")
            .cloned()
            .unwrap_or_else(|| J::obj(Vec::<(String, J)>::new()));
        println!(
            "{:<26} attempts={} generated={} consumed={} selected={} emitted={} refused={} duplicates={} skipped={} classes={}",
            name,
            attempts,
            generated,
            consumed,
            selected,
            emitted,
            refused,
            duplicates,
            skipped,
            py_counter_repr(&classes)
        );
    }
    println!(
        "total_variants={} distinct={}",
        all_variants.len(),
        digest_counts.len()
    );
    println!("manifest={}", paths.rel(&paths.manifest));
    Ok(0)
}
