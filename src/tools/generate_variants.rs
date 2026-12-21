//! Native Rust port of `research/experiments/xcii464/generate_variants.py`
//! (T11.131.7f).
//!
//! Three emission-only mutation operators over x86 `bignum_madd`: register
//! permutation, conservative schedule reordering and dead-flag-guarded
//! instruction substitution. No HOL is run and no kernel verdict is claimed.

use std::collections::{BTreeSet, HashMap};
use std::fs;
use std::io::Write;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use crate::tools::asm_mutations::{self as am, Instruction, PyRandom};
use crate::tools::experiment_identity::{self, resolve_path};
use crate::tools::measurement_util::py_round;
use crate::tools::py_json::{self, ParseOptions, J};

pub const SEED: i64 = 464;
pub const SEED_REORDER: i64 = 4641;
pub const SEED_SUBST: i64 = 4661;
pub const N_WANTED: usize = 50;
pub const ENDBR64_BYTES: u64 = 4;
pub const REORDER_WINDOW: usize = 3;
pub const DEFAULT_TAG: &str = "xcii464";
pub const DEFAULT_EXPERIMENT: &str = "XCII.464";
pub const ROLES: &[&str] = &["c", "h", "l", "x", "y", "i", "k", "m"];
pub const REGISTERS: &[&str] = &["rbx", "rbp", "r10", "r11", "r12", "r13", "r14", "r15"];
pub const GCC: &str = "/usr/bin/gcc";
pub const AS: &str = "/usr/bin/as";
pub const OBJCOPY: &str = "/usr/bin/objcopy";
pub const OBJDUMP: &str = "/usr/bin/objdump";

pub fn original_role_pairs() -> Vec<(&'static str, &'static str)> {
    vec![
        ("c", "r15"),
        ("h", "r14"),
        ("l", "r13"),
        ("x", "r12"),
        ("y", "r11"),
        ("i", "rbx"),
        ("k", "r10"),
        ("m", "rbp"),
    ]
}

#[derive(Clone, Debug)]
pub struct GeneratorPaths {
    pub repo: PathBuf,
    pub original_src: PathBuf,
    pub original_obj: PathBuf,
    pub include: PathBuf,
    pub query: PathBuf,
    pub emit: PathBuf,
    pub harness: PathBuf,
    pub pass_close: PathBuf,
    pub default_out_root: PathBuf,
    pub default_manifest: PathBuf,
    pub default_s2n_obj_dir: PathBuf,
    pub bench: PathBuf,
    pub src_dir: PathBuf,
    pub obj_dir: PathBuf,
    pub ans_dir: PathBuf,
    pub log_dir: PathBuf,
    pub sem_dir: PathBuf,
    pub query_dir: PathBuf,
    pub s2n_obj_dir: PathBuf,
    pub tag: String,
    pub manifest: PathBuf,
    pub experiment: String,
}

impl GeneratorPaths {
    pub fn new(repo: &Path) -> Self {
        let repo = resolve_path(repo);
        let default_out_root = repo.join(".bench/xcii464");
        let default_manifest = repo.join("research/experiments/xcii464/manifest.json");
        let default_s2n_obj_dir = repo.join(".bench/s2n-bignum/x86/generic");
        let mut paths = GeneratorPaths {
            original_src: repo.join(".bench/s2n-bignum/x86/generic/bignum_madd.S"),
            original_obj: repo.join(".bench/s2n-bignum/x86/generic/bignum_madd.o"),
            include: repo.join(".bench/s2n-bignum/include"),
            query: repo.join(".bench/xcii339/x86madd/query.txt"),
            emit: repo.join("target/debug/emit_x86"),
            harness: repo.join("research/experiments/xcii460/madd_harness.c"),
            pass_close: repo.join("src/tools/arith_derive/pass_close.rs"),
            default_out_root: default_out_root.clone(),
            default_manifest: default_manifest.clone(),
            default_s2n_obj_dir: default_s2n_obj_dir.clone(),
            bench: default_out_root.clone(),
            src_dir: default_out_root.join("src"),
            obj_dir: default_out_root.join("obj"),
            ans_dir: default_out_root.join("answer"),
            log_dir: default_out_root.join("logs"),
            sem_dir: default_out_root.join("sem"),
            query_dir: default_out_root.join("query"),
            s2n_obj_dir: default_s2n_obj_dir,
            tag: DEFAULT_TAG.to_string(),
            manifest: default_manifest,
            experiment: DEFAULT_EXPERIMENT.to_string(),
            repo,
        };
        paths.recompute_dirs();
        paths
    }

    fn recompute_dirs(&mut self) {
        self.src_dir = self.bench.join("src");
        self.obj_dir = self.bench.join("obj");
        self.ans_dir = self.bench.join("answer");
        self.log_dir = self.bench.join("logs");
        self.sem_dir = self.bench.join("sem");
        self.query_dir = self.bench.join("query");
    }

    pub fn abspath(&self, path: &str) -> PathBuf {
        let given = Path::new(path);
        if given.is_absolute() {
            resolve_path(given)
        } else {
            resolve_path(&self.repo.join(given))
        }
    }

    /// Python `configure_paths(out_root=None, manifest_path=None, tag=None)`.
    pub fn configure(
        &mut self,
        out_root: Option<&str>,
        manifest_path: Option<&str>,
        tag: Option<&str>,
    ) {
        match out_root {
            None => self.bench = self.default_out_root.clone(),
            Some(value) => self.bench = self.abspath(value),
        }
        self.recompute_dirs();
        if self.bench == self.default_out_root {
            self.s2n_obj_dir = self.default_s2n_obj_dir.clone();
            self.tag = DEFAULT_TAG.to_string();
            if manifest_path.is_none() {
                self.manifest = self.default_manifest.clone();
            }
        } else {
            self.s2n_obj_dir = self.default_s2n_obj_dir.clone();
            self.tag = match tag {
                Some(value) if !value.is_empty() => value.to_string(),
                _ => self
                    .bench
                    .file_name()
                    .and_then(|name| name.to_str())
                    .unwrap_or("")
                    .to_string(),
            };
            if manifest_path.is_none() {
                self.manifest = self.bench.join("generator-manifest.json");
            }
        }
        if let Some(value) = manifest_path {
            self.manifest = self.abspath(value);
        }
    }

    pub fn rel(&self, path: &Path) -> String {
        let resolved = resolve_path(path);
        match resolved.strip_prefix(&self.repo) {
            Ok(rel) => rel.to_string_lossy().replace('\\', "/"),
            Err(_) => path.to_string_lossy().into_owned(),
        }
    }
}

pub fn sha256_bytes(data: &[u8]) -> String {
    experiment_identity::sha256_bytes(data)
}

pub fn sha256_file(path: &Path) -> Result<String, String> {
    experiment_identity::sha256_file(path).map_err(|e| e.0)
}

pub fn die_message(message: &str) -> String {
    format!("generate_variants: {message} (refusing; nothing is fetched)")
}

pub fn need_file(path: &Path) -> Result<(), String> {
    if !path.is_file() {
        return Err(format!("missing input {}", path.display()));
    }
    Ok(())
}

pub fn need_tool(path: &Path) -> Result<(), String> {
    let executable = fs::metadata(path)
        .map(|meta| meta.is_file() && meta.permissions().mode() & 0o111 != 0)
        .unwrap_or(false);
    if !executable {
        return Err(format!("missing executable {}", path.display()));
    }
    Ok(())
}

/// Python `load_object_digests(paths)`.
pub fn load_object_digests(paths: &[PathBuf]) -> Result<BTreeSet<String>, String> {
    let mut digests = BTreeSet::new();
    for path in paths {
        if !path.is_file() {
            continue;
        }
        let text =
            fs::read_to_string(path).map_err(|error| format!("{}: {error}", path.display()))?;
        let data = py_json::parse(&text, ParseOptions::relaxed())
            .map_err(|error| format!("{}: {error:?}", path.display()))?;
        if let Some(J::Arr(variants)) = data.get("variants") {
            for variant in variants {
                if let Some(J::Str(value)) = variant.get("object_sha256") {
                    if value.len() == 64
                        && value
                            .bytes()
                            .all(|b| (b as char).is_ascii_digit() || (b'a'..=b'f').contains(&b))
                    {
                        digests.insert(value.clone());
                    }
                }
            }
        }
    }
    Ok(digests)
}

pub fn check_inputs(paths: &GeneratorPaths) -> Result<(), String> {
    need_file(&paths.original_src)?;
    need_file(&paths.original_obj)?;
    need_file(&paths.include.join("_internal_s2n_bignum_x86.h"))?;
    need_file(&paths.query)?;
    need_tool(&paths.emit)?;
    if !paths.harness.is_file() {
        eprintln!(
            "generate_variants: harness {} absent; semantics will be skipped",
            paths.harness.display()
        );
    }
    for tool in [GCC, AS, OBJCOPY, OBJDUMP] {
        need_tool(Path::new(tool))?;
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Register-permutation sources
// ---------------------------------------------------------------------------

fn generate_permutations(pool: &[usize]) -> Vec<Vec<usize>> {
    fn recurse(
        pool: &[usize],
        used: &mut [bool],
        current: &mut Vec<usize>,
        out: &mut Vec<Vec<usize>>,
    ) {
        if current.len() == pool.len() {
            out.push(current.clone());
            return;
        }
        for (index, &value) in pool.iter().enumerate() {
            if !used[index] {
                used[index] = true;
                current.push(value);
                recurse(pool, used, current, out);
                current.pop();
                used[index] = false;
            }
        }
    }
    let mut out = Vec::new();
    let mut used = vec![false; pool.len()];
    let mut current = Vec::new();
    recurse(pool, &mut used, &mut current, &mut out);
    out
}

/// `(canonical_index, permutation)` in Python `random.Random(seed).shuffle`
/// order over `itertools.permutations(REGISTERS)`.
pub fn permutation_sequence(seed: i64) -> Vec<(usize, Vec<&'static str>)> {
    let pool: Vec<usize> = (0..REGISTERS.len()).collect();
    let canonical = generate_permutations(&pool);
    let mut index_of: HashMap<Vec<usize>, usize> = HashMap::new();
    for (index, perm) in canonical.iter().enumerate() {
        index_of.insert(perm.clone(), index);
    }
    let mut order = canonical.clone();
    PyRandom::new(seed).shuffle(&mut order);
    order
        .into_iter()
        .map(|perm| {
            let index = *index_of.get(&perm).unwrap_or(&0);
            let regs: Vec<&'static str> = perm.iter().map(|&i| REGISTERS[i]).collect();
            (index, regs)
        })
        .collect()
}

fn role_define_parse(line: &str) -> Option<(char, String)> {
    let rest = line.strip_prefix("#define ")?;
    let mut chars = rest.chars();
    let role = chars.next()?;
    if !ROLES.contains(&role.to_string().as_str()) {
        return None;
    }
    let remainder = chars.as_str();
    if !remainder.starts_with(' ') {
        return None;
    }
    let value = remainder[1..].trim_end_matches('\n');
    if value.is_empty() || value.chars().any(|c| c.is_whitespace()) {
        return None;
    }
    Some((role, value.to_string()))
}

/// Rewrite only the eight role `#define` lines.
pub fn rewrite_source(text: &str, assignment: &[(char, &str)]) -> Result<String, String> {
    let lines: Vec<&str> = crate::tools::gov_util::splitlines_keepends_py(text);
    let mut new_lines: Vec<String> = lines.iter().map(|line| (*line).to_string()).collect();
    let mut changed = 0usize;
    for (i, line) in lines.iter().enumerate() {
        let stripped = line.strip_suffix('\n').unwrap_or(line);
        if let Some((role, _)) = role_define_parse(stripped) {
            let replacement = assignment
                .iter()
                .find(|(r, _)| *r == role)
                .map(|(_, reg)| *reg)
                .unwrap_or("");
            new_lines[i] = format!("#define {role} {replacement}\n");
            changed += 1;
        }
    }
    if changed != 8 {
        return Err(format!("expected 8 role #define lines, found {changed}"));
    }
    Ok(new_lines.concat())
}

pub struct Spec {
    pub source: String,
    pub meta: J,
}

pub fn register_spec_at(
    original_text: &str,
    seq: &[(usize, Vec<&'static str>)],
    position: usize,
) -> Option<Result<Spec, String>> {
    let (canonical_index, regs) = seq.get(position)?;
    let assignment: Vec<(char, &str)> = ROLES
        .iter()
        .zip(regs.iter())
        .map(|(role, reg)| (role.chars().next().unwrap(), *reg))
        .collect();
    let source = match rewrite_source(original_text, &assignment) {
        Ok(source) => source,
        Err(error) => return Some(Err(error)),
    };
    let role_map = J::obj(
        ROLES
            .iter()
            .zip(regs.iter())
            .map(|(role, reg)| ((*role).to_string(), J::str(*reg)))
            .collect::<Vec<_>>(),
    );
    let meta = J::obj(vec![
        ("operator", J::str("register_permutation")),
        ("canonical_perm_index", J::uint(*canonical_index as u64)),
        ("role_map", role_map),
    ]);
    Some(Ok(Spec { source, meta }))
}

pub fn schedule_reordering_specs_target(plain_text: &str, seed: i64, target: usize) -> Vec<J> {
    let items = am::parse(plain_text);
    am::generate_reorders(&items, seed, target, REORDER_WINDOW)
        .into_iter()
        .map(|mut spec| {
            if let Some(meta) = spec.get_mut("meta") {
                meta.insert("operator", J::str("schedule_reordering"));
            }
            spec
        })
        .collect()
}

pub fn schedule_reordering_specs(plain_text: &str, seed: i64) -> Vec<J> {
    schedule_reordering_specs_target(plain_text, seed, N_WANTED * 2)
}

pub fn instruction_substitution_specs_target(plain_text: &str, seed: i64) -> Vec<J> {
    let items = am::parse(plain_text);
    am::generate_substitutions(&items, seed, N_WANTED * 2)
        .into_iter()
        .map(|mut spec| {
            if let Some(meta) = spec.get_mut("meta") {
                meta.insert("operator", J::str("instruction_substitution"));
            }
            spec
        })
        .collect()
}

pub fn instruction_substitution_specs(plain_text: &str, seed: i64) -> Vec<J> {
    instruction_substitution_specs_target(plain_text, seed)
}

pub enum SpecSource {
    Register {
        original_text: String,
        seq: Vec<(usize, Vec<&'static str>)>,
        pos: usize,
    },
    Static {
        specs: Vec<J>,
        pos: usize,
    },
}

impl SpecSource {
    pub fn register(original_text: &str, seed: i64) -> Self {
        SpecSource::Register {
            original_text: original_text.to_string(),
            seq: permutation_sequence(seed),
            pos: 0,
        }
    }

    pub fn schedule(plain_text: &str, seed: i64) -> Self {
        SpecSource::Static {
            specs: schedule_reordering_specs(plain_text, seed),
            pos: 0,
        }
    }

    pub fn substitution(plain_text: &str, seed: i64) -> Self {
        SpecSource::Static {
            specs: instruction_substitution_specs(plain_text, seed),
            pos: 0,
        }
    }

    pub fn from_static(specs: Vec<J>) -> Self {
        SpecSource::Static { specs, pos: 0 }
    }

    pub fn next_spec(&mut self) -> Option<Result<Spec, String>> {
        match self {
            SpecSource::Register {
                original_text,
                seq,
                pos,
            } => {
                let current = *pos;
                *pos += 1;
                register_spec_at(original_text, seq, current)
            }
            SpecSource::Static { specs, pos } => {
                let current = *pos;
                *pos += 1;
                let spec = specs.get(current)?;
                let source = spec
                    .get("source")
                    .and_then(J::as_str)
                    .unwrap_or("")
                    .to_string();
                let meta = spec
                    .get("meta")
                    .cloned()
                    .unwrap_or_else(|| J::obj(Vec::<(String, J)>::new()));
                Some(Ok(Spec { source, meta }))
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Layout derivation, assembly, emission
// ---------------------------------------------------------------------------

fn parse_ret_line(line: &str) -> Option<u64> {
    let trimmed = line.trim();
    let colon = trimmed.find(':')?;
    let addr = &trimmed[..colon];
    if addr.is_empty() || !addr.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    let rest = trimmed[colon + 1..].trim();
    if rest == "ret" || rest == "retq" {
        u64::from_str_radix(addr, 16).ok()
    } else {
        None
    }
}

/// Decode `(ret_full, ret_stripped, text_size)` from an object.
pub fn decode_layout(obj_path: &Path) -> Result<(u64, u64, u64), String> {
    let output = Command::new(OBJDUMP)
        .arg("-d")
        .arg("--no-show-raw-insn")
        .arg(obj_path)
        .output()
        .map_err(|error| format!("objdump failed for {}: {error}", obj_path.display()))?;
    if !output.status.success() {
        return Err(format!(
            "objdump failed for {}: {}",
            obj_path.display(),
            String::from_utf8_lossy(&output.stderr)
        ));
    }
    let text = String::from_utf8_lossy(&output.stdout);
    if !text.contains("\tendbr64") && !text.contains(" endbr64") {
        return Err(format!("{}: no endbr64 in disassembly", obj_path.display()));
    }
    let rets: Vec<u64> = text.lines().filter_map(parse_ret_line).collect();
    if rets.len() != 1 {
        let rendered: Vec<String> = rets.iter().map(|v| v.to_string()).collect();
        return Err(format!(
            "{}: expected exactly one ret, found [{}]",
            obj_path.display(),
            rendered.join(", ")
        ));
    }
    let ret_full = rets[0];
    if ret_full < ENDBR64_BYTES {
        return Err(format!(
            "{}: ret offset below endbr64 strip",
            obj_path.display()
        ));
    }
    Ok((ret_full, ret_full - ENDBR64_BYTES, ret_full + 1))
}

fn find_layout_number(text: &str, prefix: &str, suffix: &str) -> Option<u64> {
    let start = text.find(prefix)?;
    let rest = &text[start + prefix.len()..];
    let end = rest.find(suffix)?;
    let token = &rest[..end];
    if !token.starts_with("0x") || token.len() <= 2 {
        return None;
    }
    if !token[2..]
        .chars()
        .all(|c| c.is_ascii_hexdigit() || c.is_ascii_lowercase())
    {
        return None;
    }
    if !token[2..]
        .chars()
        .all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(&(c as u8)))
    {
        return None;
    }
    u64::from_str_radix(&token[2..], 16).ok()
}

/// Parse the two layout numerals from a frozen query.
pub fn parse_frozen_layout(query_text: &str) -> Result<(u64, u64), String> {
    let span = find_layout_number(query_text, "(word pc,", ")");
    let exit = find_layout_number(query_text, "read RIP s = word (pc + ", ")");
    match (span, exit) {
        (Some(span), Some(exit)) => Ok((span, exit)),
        _ => Err("frozen query layout numerals not found".to_string()),
    }
}

/// Change only the two layout numerals in the frozen query.
pub fn generate_query(frozen_text: &str, span: u64, exit_label: u64) -> Result<String, String> {
    let (old_span, old_exit) = parse_frozen_layout(frozen_text)?;
    let span_token = format!("(word pc,0x{old_span:x})");
    let exit_token = format!("pc + 0x{old_exit:x}");
    if frozen_text.matches(&span_token).count() != 1
        || frozen_text.matches(&exit_token).count() != 1
    {
        return Err("frozen layout tokens are not unique".to_string());
    }
    let mut query = frozen_text.replace(&span_token, &format!("(word pc,0x{span:x})"));
    query = query.replace(&exit_token, &format!("pc + 0x{exit_label:x}"));
    let changed = frozen_text
        .lines()
        .zip(query.lines())
        .filter(|(a, b)| a != b)
        .count();
    let same = span == old_span && exit_label == old_exit;
    let expected = if same { 0 } else { 2 };
    if changed != expected {
        return Err(format!("generated query changed {changed} lines"));
    }
    Ok(query)
}

pub fn assemble(src_path: &Path, obj_path: &Path, include: &Path) -> (bool, String) {
    let pre = match Command::new(GCC)
        .arg("-E")
        .arg(format!("-I{}", include.display()))
        .arg(src_path)
        .output()
    {
        Ok(output) => output,
        Err(error) => return (false, format!("{error}")),
    };
    if !pre.status.success() {
        return (false, String::from_utf8_lossy(&pre.stderr).into_owned());
    }
    let mut child = match Command::new(AS)
        .arg("-o")
        .arg(obj_path)
        .arg("-")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
    {
        Ok(child) => child,
        Err(error) => return (false, format!("{error}")),
    };
    if let Some(mut stdin) = child.stdin.take() {
        let _ = stdin.write_all(&pre.stdout);
    }
    match child.wait_with_output() {
        Ok(output) => {
            if output.status.success() {
                (true, String::new())
            } else {
                (false, String::from_utf8_lossy(&output.stderr).into_owned())
            }
        }
        Err(error) => (false, format!("{error}")),
    }
}

pub fn run_emitter(
    paths: &GeneratorPaths,
    obj_path: &Path,
    query_path: &Path,
    out_path: &Path,
) -> (i32, String, String) {
    let output = Command::new(&paths.emit)
        .arg("--object")
        .arg(obj_path)
        .arg("--query")
        .arg(query_path)
        .arg("--theorem")
        .arg("BIGNUM_MADD_CORRECT")
        .arg("--op")
        .arg("madd")
        .arg("--mode")
        .arg("answer")
        .arg("--out")
        .arg(out_path)
        .current_dir(&paths.repo)
        .output();
    match output {
        Ok(output) => (
            output.status.code().unwrap_or(-1),
            String::from_utf8_lossy(&output.stdout).into_owned(),
            String::from_utf8_lossy(&output.stderr).into_owned(),
        ),
        Err(error) => (-1, String::new(), format!("{error}")),
    }
}

pub fn classify_refusal(stderr: &str) -> &'static str {
    let text = stderr.trim();
    if text.is_empty() {
        return "none";
    }
    if text.contains("is not an instruction boundary") || text.contains("short-exit-mismatch") {
        return "exit-offset-mismatch";
    }
    if text.contains("outer contract refuses") {
        return "outer-composition-refused";
    }
    if text.contains("EXIT_CONSERVATION_UNCLOSED") {
        return "exit-conservation-unclosed";
    }
    if text.contains("REFUSED at close") {
        return "refused-at-close";
    }
    if text.contains("REFUSED by structure") {
        return "refused-by-structure";
    }
    if text.contains("REFUSED") {
        return "refused-other";
    }
    "other-error"
}

pub fn arm_result(
    paths: &GeneratorPaths,
    index: usize,
    rc: i32,
    out: &str,
    err: &str,
    answer_path: &Path,
) -> J {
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
    let mut contains_close = false;
    let mut contains_literal = false;
    if rc == 0 && answer_path.is_file() {
        if let Ok(data) = fs::read(answer_path) {
            answer_sha = J::str(sha256_bytes(&data));
            answer_bytes = J::uint(data.len() as u64);
            contains_close = data
                .windows(b"MADD_PASS_CARRIES".len())
                .any(|w| w == b"MADD_PASS_CARRIES");
            contains_literal = data
                .windows(b"PASS_CLOSE_TACTIC".len())
                .any(|w| w == b"PASS_CLOSE_TACTIC");
        }
    } else if answer_path.exists() {
        let _ = fs::remove_file(answer_path);
    }
    J::obj(vec![
        ("index", J::uint(index as u64)),
        ("emitter_rc", J::int(rc as i64)),
        ("route_lines", J::arr(route_lines)),
        ("wrote", wrote),
        (
            "answer",
            if rc == 0 {
                J::str(paths.rel(answer_path))
            } else {
                J::Null
            },
        ),
        ("answer_sha256", answer_sha),
        ("answer_bytes", answer_bytes),
        ("contains_MADD_PASS_CARRIES", J::bool(contains_close)),
        (
            "contains_literal_PASS_CLOSE_TACTIC",
            J::bool(contains_literal),
        ),
        (
            "refusal_class",
            if rc == 0 {
                J::Null
            } else {
                J::str(classify_refusal(err))
            },
        ),
        (
            "refusal_text",
            if rc == 0 { J::Null } else { J::str(err.trim()) },
        ),
        ("duplicate_of", J::arr(Vec::new())),
    ])
}

fn add_count(counts: &mut Vec<(String, usize)>, key: &str) {
    if let Some(entry) = counts.iter_mut().find(|(name, _)| name == key) {
        entry.1 += 1;
    } else {
        counts.push((key.to_string(), 1));
    }
}

pub fn summarise(results: &mut [J]) -> J {
    let mut emitted_indices = Vec::new();
    let mut refused_indices = Vec::new();
    let mut refusal_counts: Vec<(String, usize)> = Vec::new();
    for (position, result) in results.iter().enumerate() {
        let rc = result.get("emitter_rc").and_then(J::as_i64).unwrap_or(-1);
        if rc == 0 {
            emitted_indices.push(position);
        } else {
            refused_indices.push(position);
            let class = result
                .get("refusal_class")
                .and_then(J::as_str)
                .unwrap_or("other-error")
                .to_string();
            add_count(&mut refusal_counts, &class);
        }
    }
    let mut by_hash: Vec<(String, Vec<usize>)> = Vec::new();
    for &position in &emitted_indices {
        let digest = results[position]
            .get("answer_sha256")
            .and_then(J::as_str)
            .unwrap_or("null")
            .to_string();
        let index = results[position]
            .get("index")
            .and_then(J::as_i64)
            .unwrap_or(0) as usize;
        if let Some((_, indices)) = by_hash.iter_mut().find(|(d, _)| *d == digest) {
            indices.push(index);
        } else {
            by_hash.push((digest, vec![index]));
        }
    }
    for (_, indices) in &by_hash {
        if indices.len() > 1 {
            for result in results.iter_mut() {
                let idx = result.get("index").and_then(J::as_i64).unwrap_or(-1) as usize;
                if indices.contains(&idx) {
                    let others: Vec<J> = indices
                        .iter()
                        .filter(|&&i| i != idx)
                        .map(|&i| J::uint(i as u64))
                        .collect();
                    result.insert("duplicate_of", J::arr(others));
                }
            }
        }
    }
    let total = results.len();
    let emitted_len = emitted_indices.len();
    let refused_len = refused_indices.len();
    let percent_emitted = if total > 0 {
        py_round(100.0 * emitted_len as f64 / total as f64, 2)
    } else {
        0.0
    };
    let percent_refused = if total > 0 {
        py_round(100.0 * refused_len as f64 / total as f64, 2)
    } else {
        0.0
    };
    let mut duplicate_groups = Vec::new();
    for (digest, indices) in &by_hash {
        if indices.len() > 1 {
            duplicate_groups.push((
                digest.clone(),
                J::arr(indices.iter().map(|&i| J::uint(i as u64)).collect()),
            ));
        }
    }
    J::obj(vec![
        ("assembled", J::uint(total as u64)),
        ("emitted", J::uint(emitted_len as u64)),
        ("refused", J::uint(refused_len as u64)),
        (
            "pass_rate",
            J::obj(vec![
                (
                    "emitted_over_assembled",
                    J::str(format!("{emitted_len}/{total}")),
                ),
                ("percent", J::Float(percent_emitted)),
            ]),
        ),
        (
            "refusal_rate",
            J::obj(vec![
                (
                    "refused_over_assembled",
                    J::str(format!("{refused_len}/{total}")),
                ),
                ("percent", J::Float(percent_refused)),
            ]),
        ),
        (
            "refusal_class_counts",
            J::obj(
                refusal_counts
                    .into_iter()
                    .map(|(name, count)| (name, J::uint(count as u64)))
                    .collect::<Vec<_>>(),
            ),
        ),
        ("distinct_answer_hashes", J::uint(by_hash.len() as u64)),
        ("duplicate_answer_groups", J::obj(duplicate_groups)),
    ])
}

// ---------------------------------------------------------------------------
// Semantics
// ---------------------------------------------------------------------------

pub fn run_semantics(paths: &GeneratorPaths, index: usize, variant_obj: &Path, tag: &str) -> J {
    let renamed = paths.sem_dir.join(format!("{tag}_{index:03}_renamed.o"));
    let rename = Command::new(OBJCOPY)
        .arg("--redefine-sym")
        .arg("bignum_madd=bignum_madd_variant")
        .arg(variant_obj)
        .arg(&renamed)
        .output();
    let rename = match rename {
        Ok(output) => output,
        Err(error) => {
            return J::obj(vec![
                ("index", J::uint(index as u64)),
                ("ran", J::bool(false)),
                ("stage", J::str("objcopy")),
                ("output", J::str(error.to_string())),
            ])
        }
    };
    if !rename.status.success() {
        return J::obj(vec![
            ("index", J::uint(index as u64)),
            ("ran", J::bool(false)),
            ("stage", J::str("objcopy")),
            (
                "output",
                J::str(String::from_utf8_lossy(&rename.stderr).into_owned()),
            ),
        ]);
    }
    let exe = paths.sem_dir.join(format!("{tag}_{index:03}"));
    let link = Command::new(GCC)
        .arg("-O2")
        .arg("-Wall")
        .arg("-Wextra")
        .arg("-o")
        .arg(&exe)
        .arg(&paths.harness)
        .arg(&paths.original_obj)
        .arg(&renamed)
        .output();
    let link = match link {
        Ok(output) => output,
        Err(error) => {
            return J::obj(vec![
                ("index", J::uint(index as u64)),
                ("ran", J::bool(false)),
                ("stage", J::str("link")),
                ("output", J::str(error.to_string())),
            ])
        }
    };
    if !link.status.success() {
        return J::obj(vec![
            ("index", J::uint(index as u64)),
            ("ran", J::bool(false)),
            ("stage", J::str("link")),
            (
                "output",
                J::str(String::from_utf8_lossy(&link.stderr).into_owned()),
            ),
        ]);
    }
    let run = Command::new(&exe).output();
    match run {
        Ok(run) => {
            let out = String::from_utf8_lossy(&run.stdout).into_owned();
            let err = String::from_utf8_lossy(&run.stderr).into_owned();
            let pass = out.contains("SEMANTICS_PASS") && !out.contains("SEMANTICS_FAIL");
            J::obj(vec![
                ("index", J::uint(index as u64)),
                ("ran", J::bool(true)),
                ("exit_code", J::int(run.status.code().unwrap_or(-1) as i64)),
                ("output", J::str(format!("{out}{err}"))),
                ("semantics_pass", J::bool(pass)),
            ])
        }
        Err(error) => J::obj(vec![
            ("index", J::uint(index as u64)),
            ("ran", J::bool(false)),
            ("stage", J::str("run")),
            ("output", J::str(error.to_string())),
        ]),
    }
}

pub fn select_semantics(results: &[J], prefer: Option<&[usize]>) -> Vec<usize> {
    let emitted: Vec<usize> = results
        .iter()
        .filter(|r| r.get("emitter_rc").and_then(J::as_i64) == Some(0))
        .map(|r| r.get("index").and_then(J::as_i64).unwrap_or(0) as usize)
        .collect();
    let refused: Vec<usize> = results
        .iter()
        .filter(|r| r.get("emitter_rc").and_then(J::as_i64) != Some(0))
        .map(|r| r.get("index").and_then(J::as_i64).unwrap_or(0) as usize)
        .collect();
    let mut selected: Vec<usize> = Vec::new();
    fn add(selected: &mut Vec<usize>, index: usize) {
        if !selected.contains(&index) {
            selected.push(index);
        }
    }
    if let Some(prefer) = prefer {
        for &index in prefer {
            add(&mut selected, index);
        }
    }
    if let Some(&first) = emitted.first() {
        add(&mut selected, first);
    }
    if let Some(&first) = refused.first() {
        add(&mut selected, first);
    }
    for result in results {
        if selected.len() >= 5 {
            break;
        }
        let index = result.get("index").and_then(J::as_i64).unwrap_or(0) as usize;
        add(&mut selected, index);
    }
    selected.truncate(5);
    selected
}

// ---------------------------------------------------------------------------
// Labels / targets integrity
// ---------------------------------------------------------------------------

pub fn labels_and_targets(items: &[Instruction]) -> (BTreeSet<String>, BTreeSet<String>) {
    let mut labels = BTreeSet::new();
    let mut targets = BTreeSet::new();
    for item in items {
        let text = item.text.trim();
        if !item.instr && text.ends_with(':') && !text.starts_with('.') {
            labels.insert(text.trim_end_matches(':').to_string());
        }
        if item.instr && item.control && !item.operands.is_empty() {
            if let Some(last) = item.operands.last() {
                let target = last.trim();
                if !target.is_empty() && !target.starts_with('[') && target != "rsp" {
                    targets.insert(target.to_string());
                }
            }
        }
    }
    (labels, targets)
}

// ---------------------------------------------------------------------------
// Generic operator runner
// ---------------------------------------------------------------------------

fn meta_has_key(meta: &J, key: &str) -> bool {
    meta.get(key).is_some()
}

pub fn run_operator(
    paths: &GeneratorPaths,
    name: &str,
    description: &str,
    mut specs: SpecSource,
    base_items: Option<&[Instruction]>,
    base_text_size: u64,
    base_ret: u64,
    dedupe_digests: Option<&BTreeSet<String>>,
) -> Result<J, String> {
    let mut variants: Vec<J> = Vec::new();
    let mut frozen_results: Vec<J> = Vec::new();
    let mut generated_results: Vec<J> = Vec::new();
    let mut assemble_failures: Vec<J> = Vec::new();
    let mut duplicates: Vec<J> = Vec::new();
    let mut seen_objects: BTreeSet<String> = BTreeSet::new();
    let known_objects: BTreeSet<String> = dedupe_digests.cloned().unwrap_or_default();
    let mut attempts = 0usize;
    let query_text = fs::read_to_string(&paths.query)
        .map_err(|error| format!("cannot read {}: {error}", paths.query.display()))?;

    while let Some(spec_result) = specs.next_spec() {
        if variants.len() >= N_WANTED {
            break;
        }
        let spec = spec_result?;
        attempts += 1;
        let index = variants.len();
        let src_path = paths.src_dir.join(format!("{name}_{index:03}.S"));
        let obj_path = paths.obj_dir.join(format!("{name}_{index:03}.o"));
        fs::write(&src_path, &spec.source)
            .map_err(|error| format!("cannot write {}: {error}", src_path.display()))?;

        let (ok, err) = assemble(&src_path, &obj_path, &paths.include);
        if !ok {
            assemble_failures.push(J::obj(vec![
                ("attempt", J::uint((attempts - 1) as u64)),
                ("meta", spec.meta.clone()),
                ("error", J::str(err.trim())),
            ]));
            continue;
        }
        let obj_sha = sha256_file(&obj_path)?;
        let repeated = seen_objects.contains(&obj_sha)
            || (dedupe_digests.is_some() && known_objects.contains(&obj_sha));
        if repeated {
            if dedupe_digests.is_some() {
                let kind = if known_objects.contains(&obj_sha) {
                    "known"
                } else {
                    "within-run"
                };
                duplicates.push(J::obj(vec![
                    ("attempt", J::uint((attempts - 1) as u64)),
                    ("meta", spec.meta.clone()),
                    ("object_sha256", J::str(&obj_sha)),
                    ("kind", J::str(kind)),
                ]));
            } else {
                assemble_failures.push(J::obj(vec![
                    ("attempt", J::uint((attempts - 1) as u64)),
                    ("meta", spec.meta.clone()),
                    ("error", J::str("duplicate-object")),
                ]));
            }
            continue;
        }
        seen_objects.insert(obj_sha.clone());

        if let Some(base_items) = base_items {
            let variant_items = am::parse(&spec.source);
            let (base_labels, base_targets) = labels_and_targets(base_items);
            let (var_labels, var_targets) = labels_and_targets(&variant_items);
            if var_labels != base_labels || var_targets != base_targets {
                assemble_failures.push(J::obj(vec![
                    ("attempt", J::uint((attempts - 1) as u64)),
                    ("meta", spec.meta.clone()),
                    ("error", J::str("labels-or-targets-changed")),
                ]));
                continue;
            }
        }

        let s2n_obj = paths
            .s2n_obj_dir
            .join(format!("bignum_madd_{}_{}_{index:03}.o", paths.tag, name));
        let obj_bytes = fs::read(&obj_path)
            .map_err(|error| format!("cannot read {}: {error}", obj_path.display()))?;
        fs::write(&s2n_obj, &obj_bytes)
            .map_err(|error| format!("cannot write {}: {error}", s2n_obj.display()))?;

        let (ret_full, ret_stripped, text_size) = decode_layout(&s2n_obj)?;
        let span = ret_stripped + 1;
        let exit_label = ret_stripped.wrapping_sub(10);
        let gen_text = generate_query(&query_text, span, exit_label)?;
        let gen_query_path = paths.query_dir.join(format!("{name}_{index:03}.query"));
        fs::write(&gen_query_path, &gen_text)
            .map_err(|error| format!("cannot write {}: {error}", gen_query_path.display()))?;

        let f_answer = paths.ans_dir.join(format!("{name}_{index:03}.answer"));
        let (f_rc, f_out, f_err) = run_emitter(paths, &s2n_obj, &paths.query, &f_answer);
        fs::write(paths.log_dir.join(format!("{name}_{index:03}.out")), &f_out)
            .map_err(|error| format!("cannot write log: {error}"))?;
        fs::write(paths.log_dir.join(format!("{name}_{index:03}.err")), &f_err)
            .map_err(|error| format!("cannot write log: {error}"))?;
        frozen_results.push(arm_result(paths, index, f_rc, &f_out, &f_err, &f_answer));

        let g_answer = paths
            .ans_dir
            .join(format!("{name}_{index:03}.generated.answer"));
        let (g_rc, g_out, g_err) = run_emitter(paths, &s2n_obj, &gen_query_path, &g_answer);
        fs::write(
            paths
                .log_dir
                .join(format!("{name}_{index:03}.generated.out")),
            &g_out,
        )
        .map_err(|error| format!("cannot write log: {error}"))?;
        fs::write(
            paths
                .log_dir
                .join(format!("{name}_{index:03}.generated.err")),
            &g_err,
        )
        .map_err(|error| format!("cannot write log: {error}"))?;
        generated_results.push(arm_result(paths, index, g_rc, &g_out, &g_err, &g_answer));

        let mut entry_members: Vec<(String, J)> = vec![
            ("index".to_string(), J::uint(index as u64)),
            ("attempt".to_string(), J::uint((attempts - 1) as u64)),
            ("source".to_string(), J::str(paths.rel(&src_path))),
            ("source_sha256".to_string(), J::str(sha256_file(&src_path)?)),
            ("object".to_string(), J::str(paths.rel(&s2n_obj))),
            ("object_sha256".to_string(), J::str(&obj_sha)),
            (
                "object_bytes".to_string(),
                J::uint(fs::metadata(&s2n_obj).map(|m| m.len()).unwrap_or(0)),
            ),
            ("text_size".to_string(), J::str(format!("0x{text_size:x}"))),
            (
                "ret_full_offset".to_string(),
                J::str(format!("0x{ret_full:x}")),
            ),
            (
                "ret_stripped_offset".to_string(),
                J::str(format!("0x{ret_stripped:x}")),
            ),
            (
                "derived_code_span".to_string(),
                J::str(format!("0x{span:x}")),
            ),
            (
                "derived_exit_label".to_string(),
                J::str(format!("0x{exit_label:x}")),
            ),
            (
                "layout_changed".to_string(),
                J::bool(!(text_size == base_text_size && ret_stripped == base_ret)),
            ),
            (
                "generated_query".to_string(),
                J::str(paths.rel(&gen_query_path)),
            ),
            (
                "generated_query_sha256".to_string(),
                J::str(sha256_file(&gen_query_path)?),
            ),
            (
                "generated_query_equals_frozen".to_string(),
                J::bool(gen_text == query_text),
            ),
            ("metadata".to_string(), spec.meta.clone()),
        ];
        if meta_has_key(&spec.meta, "role_map") {
            if let Some(role_map) = spec.meta.get("role_map") {
                entry_members.push(("role_map".to_string(), role_map.clone()));
            }
        }
        variants.push(J::obj(entry_members));

        let f_class = if f_rc == 0 {
            "emitted".to_string()
        } else {
            frozen_results
                .last()
                .and_then(|r| r.get("refusal_class"))
                .and_then(J::as_str)
                .unwrap_or("None")
                .to_string()
        };
        let g_class = if g_rc == 0 {
            "emitted".to_string()
        } else {
            generated_results
                .last()
                .and_then(|r| r.get("refusal_class"))
                .and_then(J::as_str)
                .unwrap_or("None")
                .to_string()
        };
        println!(
            "[{name}] variant {index:03}: ret=0x{ret_stripped:x} text=0x{text_size:x} | frozen {f_class} | generated {g_class}"
        );
    }

    let frozen_summary = summarise(&mut frozen_results);
    let generated_summary = summarise(&mut generated_results);

    let mut semantics_frozen: Vec<J> = Vec::new();
    let mut semantics_generated: Vec<J> = Vec::new();
    let frozen_selected = select_semantics(&frozen_results, None);
    let generated_selected = select_semantics(&generated_results, None);
    let arms = [
        ("frozen_query", &frozen_selected, format!("{name}_frozen")),
        (
            "generated_query",
            &generated_selected,
            format!("{name}_generated"),
        ),
    ];
    for (arm_name, selected, tag) in arms {
        if !paths.harness.is_file() {
            break;
        }
        for &index in selected {
            let object_rel = variants
                .get(index)
                .and_then(|v| v.get("object"))
                .and_then(J::as_str)
                .unwrap_or("");
            let obj = if Path::new(object_rel).is_absolute() {
                PathBuf::from(object_rel)
            } else {
                paths.repo.join(object_rel)
            };
            let result = run_semantics(paths, index, &obj, &tag);
            let pass = result
                .get("semantics_pass")
                .and_then(J::as_bool)
                .unwrap_or(false);
            println!(
                "[{name}] semantics [{arm_name}] variant {index:03}: {}",
                if pass { "PASS" } else { "FAIL/not-run" }
            );
            if arm_name == "frozen_query" {
                semantics_frozen.push(result);
            } else {
                semantics_generated.push(result);
            }
        }
    }

    if let Some(dedupe) = dedupe_digests {
        let leaked: Vec<usize> = variants
            .iter()
            .filter(|v| {
                v.get("object_sha256")
                    .and_then(J::as_str)
                    .map(|sha| known_objects.contains(sha))
                    .unwrap_or(false)
            })
            .map(|v| v.get("index").and_then(J::as_i64).unwrap_or(0) as usize)
            .collect();
        if !leaked.is_empty() {
            let rendered: Vec<String> = leaked.iter().map(|i| i.to_string()).collect();
            return Err(format!(
                "{name}: dedupe leaked known objects at indices [{}]",
                rendered.join(", ")
            ));
        }
        let _ = dedupe;
    }

    let merge_members = |mut base: Vec<(String, J)>, extra: &J| -> Vec<(String, J)> {
        if let Some(members) = extra.as_obj() {
            for (key, value) in members {
                base.push((key.clone(), value.clone()));
            }
        }
        base
    };
    let mut frozen_arm = vec![
        ("query".to_string(), J::str(paths.rel(&paths.query))),
        (
            "query_sha256".to_string(),
            J::str(sha256_file(&paths.query)?),
        ),
    ];
    frozen_arm = merge_members(frozen_arm, &frozen_summary);
    frozen_arm.push(("results".to_string(), J::arr(frozen_results)));
    frozen_arm.push((
        "semantics_selected".to_string(),
        J::arr(frozen_selected.iter().map(|&i| J::uint(i as u64)).collect()),
    ));
    frozen_arm.push(("semantics".to_string(), J::arr(semantics_frozen)));

    let mut generated_arm = vec![
        (
            "query".to_string(),
            J::str("per-variant, derived by changing only the two layout numerals"),
        ),
        (
            "note".to_string(),
            J::str(
                "specification-layout adaptation for a generality test; NOT an official benchmark pass@1 result",
            ),
        ),
    ];
    generated_arm = merge_members(generated_arm, &generated_summary);
    generated_arm.push(("results".to_string(), J::arr(generated_results)));
    generated_arm.push((
        "semantics_selected".to_string(),
        J::arr(
            generated_selected
                .iter()
                .map(|&i| J::uint(i as u64))
                .collect(),
        ),
    ));
    generated_arm.push(("semantics".to_string(), J::arr(semantics_generated)));

    let mut result_members = vec![
        ("description".to_string(), J::str(description)),
        ("requested".to_string(), J::uint(N_WANTED as u64)),
        ("assembled".to_string(), J::uint(variants.len() as u64)),
        ("assemble_failures".to_string(), J::arr(assemble_failures)),
        ("variants".to_string(), J::arr(variants.clone())),
        (
            "arms".to_string(),
            J::obj(vec![
                ("frozen_query".to_string(), J::obj(frozen_arm)),
                ("generated_query".to_string(), J::obj(generated_arm)),
            ]),
        ),
    ];
    if dedupe_digests.is_some() {
        result_members.push((
            "dedupe".to_string(),
            J::obj(vec![
                ("enabled", J::bool(true)),
                ("known_digest_count", J::uint(known_objects.len() as u64)),
                ("new", J::uint(variants.len() as u64)),
                ("repeated", J::uint(duplicates.len() as u64)),
                ("repeated_objects", J::arr(duplicates)),
            ]),
        ));
    }
    Ok(J::obj(result_members))
}

// ---------------------------------------------------------------------------
// CLI
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
pub struct Args {
    pub seed_register: i64,
    pub seed_reorder: i64,
    pub seed_substitution: i64,
    pub out_root: Option<String>,
    pub manifest: Option<String>,
    pub tag: Option<String>,
    pub experiment: String,
}

fn env_or(name: &str, default: i64) -> Result<i64, String> {
    match std::env::var(name) {
        Ok(value) => value
            .trim()
            .parse::<i64>()
            .map_err(|_| format!("invalid literal for int() with base 10: {value:?}")),
        Err(_) => Ok(default),
    }
}

pub fn parse_args(argv: &[String]) -> Result<(Args, bool), String> {
    let mut args = Args {
        seed_register: env_or("TEKMERION_SEED_REGISTER", SEED)?,
        seed_reorder: env_or("TEKMERION_SEED_REORDER", SEED_REORDER)?,
        seed_substitution: env_or("TEKMERION_SEED_SUBSTITUTION", SEED_SUBST)?,
        out_root: std::env::var("TEKMERION_OUT_ROOT").ok(),
        manifest: std::env::var("TEKMERION_MANIFEST").ok(),
        tag: std::env::var("TEKMERION_TAG").ok(),
        experiment: std::env::var("TEKMERION_EXPERIMENT")
            .unwrap_or_else(|_| DEFAULT_EXPERIMENT.to_string()),
    };
    let mut i = 0usize;
    while i < argv.len() {
        let arg = &argv[i];
        if arg == "-h" || arg == "--help" {
            return Ok((args, true));
        }
        let (name, inline) = match arg.split_once('=') {
            Some((name, value)) if name.starts_with("--") => {
                (name.to_string(), Some(value.to_string()))
            }
            _ => (arg.clone(), None),
        };
        let needs_value = matches!(
            name.as_str(),
            "--seed-register"
                | "--seed-reorder"
                | "--seed-substitution"
                | "--out-root"
                | "--manifest"
                | "--tag"
                | "--experiment"
        );
        if !needs_value {
            return Err(format!("unrecognized arguments: {arg}"));
        }
        let value = match inline {
            Some(value) => value,
            None => {
                i += 1;
                if i >= argv.len() {
                    return Err(format!("argument {name}: expected one argument"));
                }
                argv[i].clone()
            }
        };
        match name.as_str() {
            "--seed-register" => {
                args.seed_register = value.parse().map_err(|_| {
                    format!("argument --seed-register: invalid int value: {value:?}")
                })?
            }
            "--seed-reorder" => {
                args.seed_reorder = value
                    .parse()
                    .map_err(|_| format!("argument --seed-reorder: invalid int value: {value:?}"))?
            }
            "--seed-substitution" => {
                args.seed_substitution = value.parse().map_err(|_| {
                    format!("argument --seed-substitution: invalid int value: {value:?}")
                })?
            }
            "--out-root" => args.out_root = Some(value),
            "--manifest" => args.manifest = Some(value),
            "--tag" => args.tag = Some(value),
            "--experiment" => args.experiment = value,
            _ => unreachable!(),
        }
        i += 1;
    }
    Ok((args, false))
}

fn glob_files(dir: &Path, pattern_match: &dyn Fn(&str) -> bool) -> Vec<PathBuf> {
    let mut out = Vec::new();
    if let Ok(entries) = fs::read_dir(dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if !path.is_file() {
                continue;
            }
            if let Some(name) = path.file_name().and_then(|n| n.to_str()) {
                if pattern_match(name) {
                    out.push(path);
                }
            }
        }
    }
    out.sort();
    out
}

pub fn clean_stale(paths: &GeneratorPaths) {
    let prefix = format!("bignum_madd_{}_", paths.tag);
    for stale in glob_files(&paths.s2n_obj_dir, &|name| {
        name.starts_with(&prefix) && name.ends_with(".o")
    }) {
        let _ = fs::remove_file(stale);
    }
    let dirs: [(&Path, &dyn Fn(&str) -> bool); 6] = [
        (&paths.src_dir, &|n| n.ends_with(".S")),
        (&paths.obj_dir, &|n| n.ends_with(".o")),
        (&paths.ans_dir, &|n| n.ends_with(".answer")),
        (&paths.log_dir, &|_| true),
        (&paths.sem_dir, &|_| true),
        (&paths.query_dir, &|n| n.ends_with(".query")),
    ];
    for (directory, predicate) in dirs {
        for stale in glob_files(directory, predicate) {
            let _ = fs::remove_file(stale);
        }
    }
    for stale in glob_files(&paths.bench.join("pre"), &|_| true) {
        let _ = fs::remove_file(stale);
    }
}

pub fn preprocess(paths: &GeneratorPaths, src_path: &Path) -> Result<String, String> {
    let pre = Command::new(GCC)
        .arg("-E")
        .arg(format!("-I{}", paths.include.display()))
        .arg(src_path)
        .output()
        .map_err(|error| format!("preprocessing failed: {error}"))?;
    if !pre.status.success() {
        return Err(format!(
            "preprocessing failed: {}",
            String::from_utf8_lossy(&pre.stderr)
        ));
    }
    Ok(am::clean_preprocessed(&String::from_utf8_lossy(
        &pre.stdout,
    )))
}

pub fn ensure_dirs(paths: &GeneratorPaths) -> Result<(), String> {
    for directory in [
        &paths.src_dir,
        &paths.obj_dir,
        &paths.ans_dir,
        &paths.log_dir,
        &paths.sem_dir,
        &paths.query_dir,
        &paths.s2n_obj_dir,
    ] {
        fs::create_dir_all(directory)
            .map_err(|error| format!("cannot create {}: {error}", directory.display()))?;
    }
    if let Some(parent) = paths.manifest.parent() {
        fs::create_dir_all(parent)
            .map_err(|error| format!("cannot create {}: {error}", parent.display()))?;
    }
    Ok(())
}

fn provenance_pair(paths: &GeneratorPaths, key: &str, path: &Path) -> (String, J) {
    (key.to_string(), J::str(paths.rel(path)))
}

pub fn run_cli(argv: &[String], root: &Path) -> i32 {
    let (args, help) = match parse_args(argv) {
        Ok(value) => value,
        Err(error) => {
            eprintln!("usage: generate_variants.py [-h] ...");
            eprintln!("generate_variants.py: error: {error}");
            return 2;
        }
    };
    if help {
        println!("usage: generate_variants.py [-h] [--seed-register SEED_REGISTER] [--seed-reorder SEED_REORDER] [--seed-substitution SEED_SUBSTITUTION] [--out-root OUT_ROOT] [--manifest MANIFEST] [--tag TAG] [--experiment EXPERIMENT]");
        println!();
        println!("Generate x86 bignum_madd mutation variants.  With no arguments the output and seeds reproduce XCII.464.");
        return 0;
    }
    let mut paths = GeneratorPaths::new(root);
    paths.configure(
        args.out_root.as_deref(),
        args.manifest.as_deref(),
        args.tag.as_deref(),
    );
    paths.experiment = args.experiment.clone();
    if let Err(message) = check_inputs(&paths) {
        eprintln!("{}", die_message(&message));
        return 2;
    }
    if let Err(error) = ensure_dirs(&paths) {
        eprintln!("{error}");
        return 1;
    }
    clean_stale(&paths);

    let original_text = match fs::read_to_string(&paths.original_src) {
        Ok(text) => text,
        Err(error) => {
            eprintln!(
                "{}",
                die_message(&format!("cannot read original source: {error}"))
            );
            return 2;
        }
    };
    let frozen_text = match fs::read_to_string(&paths.query) {
        Ok(text) => text,
        Err(error) => {
            eprintln!("{}", die_message(&format!("cannot read query: {error}")));
            return 2;
        }
    };
    let original_obj_sha = match sha256_file(&paths.original_obj) {
        Ok(sha) => sha,
        Err(error) => {
            eprintln!("{}", die_message(&error));
            return 2;
        }
    };

    let (base_ret_full, base_ret, base_text_size) = match decode_layout(&paths.original_obj) {
        Ok(value) => value,
        Err(error) => {
            eprintln!("{error}");
            return 1;
        }
    };
    let (frozen_span, frozen_exit) = match parse_frozen_layout(&frozen_text) {
        Ok(value) => value,
        Err(error) => {
            eprintln!("{error}");
            return 1;
        }
    };
    if base_ret != 0x8e || frozen_span != base_ret + 1 || frozen_exit != base_ret - 10 {
        eprintln!(
            "{}",
            die_message("original layout deltas do not match the frozen query")
        );
        return 2;
    }
    if base_text_size - ENDBR64_BYTES != frozen_span {
        eprintln!(
            "{}",
            die_message("original .text size minus endbr64 does not equal the frozen span")
        );
        return 2;
    }
    match generate_query(&frozen_text, frozen_span, frozen_exit) {
        Ok(query) if query == frozen_text => {}
        Ok(_) => {
            eprintln!(
                "{}",
                die_message("generated original query is not byte-identical to the frozen query")
            );
            return 2;
        }
        Err(error) => {
            eprintln!("{error}");
            return 1;
        }
    }

    let baseline_answer = paths.ans_dir.join("original.answer");
    let (base_rc, base_out, base_err) =
        run_emitter(&paths, &paths.original_obj, &paths.query, &baseline_answer);
    let _ = fs::write(paths.log_dir.join("original.out"), &base_out);
    let _ = fs::write(paths.log_dir.join("original.err"), &base_err);

    let plain_text = match preprocess(&paths, &paths.original_src) {
        Ok(text) => text,
        Err(message) => {
            eprintln!("{}", die_message(&message));
            return 2;
        }
    };
    let _ = fs::create_dir_all(paths.bench.join("pre"));
    let pre_path = paths.bench.join("pre/original.clean.S");
    let _ = fs::write(&pre_path, &plain_text);
    let base_items = am::parse(&plain_text);

    let mut operators: Vec<(String, J)> = Vec::new();
    let register_block = match run_operator(
        &paths,
        "register_permutation",
        "seeded register-role permutation of the implementation (T11.77.20)",
        SpecSource::register(&original_text, args.seed_register),
        None,
        base_text_size,
        base_ret,
        None,
    ) {
        Ok(value) => value,
        Err(error) => {
            eprintln!("{error}");
            return 1;
        }
    };
    operators.push(("register_permutation".to_string(), register_block));

    let schedule_block = match run_operator(
        &paths,
        "schedule_reordering",
        "conservative independence-checked instruction reordering",
        SpecSource::schedule(&plain_text, args.seed_reorder),
        Some(&base_items),
        base_text_size,
        base_ret,
        None,
    ) {
        Ok(value) => value,
        Err(error) => {
            eprintln!("{error}");
            return 1;
        }
    };
    operators.push(("schedule_reordering".to_string(), schedule_block));

    let subst_block = match run_operator(
        &paths,
        "instruction_substitution",
        "xor->mov / lea->mov+add with dead-flag guard",
        SpecSource::substitution(&plain_text, args.seed_substitution),
        Some(&base_items),
        base_text_size,
        base_ret,
        None,
    ) {
        Ok(value) => value,
        Err(error) => {
            eprintln!("{error}");
            return 1;
        }
    };
    operators.push(("instruction_substitution".to_string(), subst_block));

    let mut manifest_members: Vec<(String, J)> = vec![
        ("experiment".to_string(), J::str(&paths.experiment)),
        (
            "task".to_string(),
            J::str("T11.77.20 mutation operators: register permutation, schedule reordering, instruction substitution (emission only)"),
        ),
        (
            "generator".to_string(),
            J::str("research/experiments/xcii464/generate_variants.py"),
        ),
        (
            "operators_order".to_string(),
            J::arr(vec![
                J::str("register_permutation"),
                J::str("schedule_reordering"),
                J::str("instruction_substitution"),
            ]),
        ),
        (
            "seeds".to_string(),
            J::obj(vec![
                ("register_permutation", J::int(args.seed_register)),
                ("schedule_reordering", J::int(args.seed_reorder)),
                ("instruction_substitution", J::int(args.seed_substitution)),
                ("reorder_window", J::uint(REORDER_WINDOW as u64)),
            ]),
        ),
        (
            "role_order".to_string(),
            J::arr(ROLES.iter().map(|r| J::str(*r)).collect()),
        ),
        (
            "registers".to_string(),
            J::arr(REGISTERS.iter().map(|r| J::str(*r)).collect()),
        ),
        (
            "original_role_map".to_string(),
            J::obj(
                original_role_pairs()
                    .into_iter()
                    .map(|(k, v)| (k.to_string(), J::str(v)))
                    .collect::<Vec<_>>(),
            ),
        ),
        (
            "fixed_abi".to_string(),
            J::obj(vec![
                ("p", J::str("rdi")),
                ("z", J::str("rsi")),
                ("n", J::str("r8")),
                ("a", J::str("rax")),
                ("d", J::str("rdx")),
            ]),
        ),
        (
            "provenance".to_string(),
            J::obj(vec![
                provenance_pair(&paths, "original_source", &paths.original_src),
                (
                    "original_source_sha256".to_string(),
                    J::str(sha256_file(&paths.original_src).unwrap_or_default()),
                ),
                provenance_pair(&paths, "original_object", &paths.original_obj),
                (
                    "original_object_sha256".to_string(),
                    J::str(original_obj_sha.clone()),
                ),
                provenance_pair(&paths, "frozen_query", &paths.query),
                (
                    "frozen_query_sha256".to_string(),
                    J::str(sha256_file(&paths.query).unwrap_or_default()),
                ),
                provenance_pair(&paths, "pass_close", &paths.pass_close),
                (
                    "pass_close_sha256".to_string(),
                    if paths.pass_close.is_file() {
                        J::str(sha256_file(&paths.pass_close).unwrap_or_default())
                    } else {
                        J::Null
                    },
                ),
                provenance_pair(&paths, "harness", &paths.harness),
                provenance_pair(&paths, "preprocessed_plain", &pre_path),
                (
                    "preprocessed_sha256".to_string(),
                    J::str(sha256_file(&pre_path).unwrap_or_default()),
                ),
            ]),
        ),
        (
            "layout_derivation".to_string(),
            J::obj(vec![
                ("endbr64_bytes_stripped", J::uint(ENDBR64_BYTES)),
                (
                    "original_ret_full_offset",
                    J::str(format!("0x{base_ret_full:x}")),
                ),
                (
                    "original_ret_stripped_offset",
                    J::str(format!("0x{base_ret:x}")),
                ),
                (
                    "original_text_size",
                    J::str(format!("0x{base_text_size:x}")),
                ),
                ("span_delta", J::str("span = ret_stripped + 1")),
                (
                    "exit_delta",
                    J::str("exit = ret_stripped - 10 (six fixed pops)"),
                ),
                ("frozen_span", J::str(format!("0x{frozen_span:x}"))),
                ("frozen_exit", J::str(format!("0x{frozen_exit:x}"))),
                ("verified_on_original", J::bool(true)),
                ("original_generated_query_equals_frozen", J::bool(true)),
            ]),
        ),
        (
            "baseline_original".to_string(),
            J::obj(vec![
                provenance_pair(&paths, "object", &paths.original_obj),
                (
                    "object_sha256".to_string(),
                    J::str(original_obj_sha.clone()),
                ),
                ("rc".to_string(), J::int(base_rc as i64)),
                (
                    "answer_sha256".to_string(),
                    if base_rc == 0 {
                        J::str(sha256_file(&baseline_answer).unwrap_or_default())
                    } else {
                        J::Null
                    },
                ),
                (
                    "answer_bytes".to_string(),
                    if base_rc == 0 {
                        J::uint(
                            fs::metadata(&baseline_answer)
                                .map(|m| m.len())
                                .unwrap_or(0),
                        )
                    } else {
                        J::Null
                    },
                ),
            ]),
        ),
        ("operators".to_string(), J::obj(operators)),
        (
            "kernel_verdict".to_string(),
            J::str("NOT RUN — no HOL; emission-level test only"),
        ),
    ];
    // Keep the manifest member ordering exactly as the Python prototype.
    let manifest = J::obj(std::mem::take(&mut manifest_members));
    if let Err(error) = write_manifest_file(&paths.manifest, &manifest) {
        eprintln!("{error}");
        return 1;
    }

    println!();
    for name in [
        "register_permutation",
        "schedule_reordering",
        "instruction_substitution",
    ] {
        let block = manifest
            .get("operators")
            .and_then(|ops| ops.get(name))
            .cloned()
            .unwrap_or(J::Null);
        for arm in ["frozen_query", "generated_query"] {
            let a = block
                .get("arms")
                .and_then(|arms| arms.get(arm))
                .cloned()
                .unwrap_or(J::Null);
            let assembled = a.get("assembled").and_then(J::as_i64).unwrap_or(0);
            let emitted = a.get("emitted").and_then(J::as_i64).unwrap_or(0);
            let refused = a.get("refused").and_then(J::as_i64).unwrap_or(0);
            let classes = a
                .get("refusal_class_counts")
                .map(|v| v.py_repr())
                .unwrap_or_else(|| "{}".to_string());
            println!(
                "{name:26} {arm:16} assembled={assembled} emitted={emitted} refused={refused} classes={classes}"
            );
        }
    }
    println!("manifest={}", paths.rel(&paths.manifest));
    0
}

pub fn write_manifest_file(path: &Path, manifest: &J) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .map_err(|error| format!("cannot create {}: {error}", parent.display()))?;
    }
    let text = format!("{}\n", manifest.dumps_pretty(2, false, true));
    fs::write(path, text).map_err(|error| format!("cannot write {}: {error}", path.display()))
}

/// Parse a JSON file into a Python-compatible value.
pub fn read_json(path: &Path) -> Result<J, String> {
    let text = fs::read_to_string(path)
        .map_err(|error| format!("cannot read {}: {error}", path.display()))?;
    py_json::parse(&text, ParseOptions::relaxed())
        .map_err(|error| format!("{}: {error:?}", path.display()))
}

/// Parse an object manifest into a spec source for the static operators.
pub fn static_specs_from_j(specs: Vec<J>) -> SpecSource {
    SpecSource::from_static(specs)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn query_layout_round_trips() {
        let query = "x (word pc,0x90) y\nread RIP s = word (pc + 0x80) z\n";
        assert_eq!(parse_frozen_layout(query).unwrap(), (0x90, 0x80));
        assert_eq!(generate_query(query, 0x90, 0x80).unwrap(), query);
        let changed = generate_query(query, 0x9a, 0x8a).unwrap();
        assert!(changed.contains("(word pc,0x9a)"));
        assert!(changed.contains("pc + 0x8a"));
    }

    #[test]
    fn rewrite_requires_eight_role_defines() {
        let text = "#define c r15\n#define h r14\n#define l r13\n#define x r12\n#define y r11\n#define i rbx\n#define k r10\n#define m rbp\nfoo\n";
        let assignment = vec![
            ('c', "rbx"),
            ('h', "rbp"),
            ('l', "r10"),
            ('x', "r11"),
            ('y', "r12"),
            ('i', "r13"),
            ('k', "r14"),
            ('m', "r15"),
        ];
        let out = rewrite_source(text, &assignment).unwrap();
        assert!(out.starts_with("#define c rbx\n"));
        assert!(out.ends_with("foo\n"));
        assert!(rewrite_source("#define c r15\n", &assignment).is_err());
    }

    #[test]
    fn refusal_classes_match() {
        assert_eq!(classify_refusal(""), "none");
        assert_eq!(
            classify_refusal("x is not an instruction boundary"),
            "exit-offset-mismatch"
        );
        assert_eq!(
            classify_refusal("outer contract refuses"),
            "outer-composition-refused"
        );
        assert_eq!(
            classify_refusal("EXIT_CONSERVATION_UNCLOSED"),
            "exit-conservation-unclosed"
        );
        assert_eq!(classify_refusal("REFUSED at close"), "refused-at-close");
        assert_eq!(
            classify_refusal("REFUSED by structure"),
            "refused-by-structure"
        );
        assert_eq!(classify_refusal("REFUSED"), "refused-other");
        assert_eq!(classify_refusal("boom"), "other-error");
    }
}
