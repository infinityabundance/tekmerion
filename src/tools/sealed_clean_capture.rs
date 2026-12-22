//! Native port of `tools/sealed_clean_capture.py` (T11.131.6g).
//!
//! Sealed-clean capture driver for single obligations: policy checks, plugin
//! generation, fork-server protocol, attempt ledger and adjudication.
//! **Not on the verdict path.**

use std::collections::BTreeMap;
use std::fs;
use std::io::{Read, Write};
use std::os::unix::fs::PermissionsExt;
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use crate::tools::attempt_ledger::{self, FinalizeArgs, RecordArgs, SwitchFields};
use crate::tools::gov_util;
use crate::tools::library_trust_guard::{self, GuardArgs};
use crate::tools::py_json::{self, ParseOptions, J};
use crate::tools::reuse_guard;
use crate::tools::sealed_capture_binding;
use crate::tools::sealed_clean_image;
use crate::tools::sha256;

pub const CAP_DEFAULT: &str = "16G";
/// Measured per-worker sealed-clean peak RSS plus margin (T11.118.12).  The
/// earlier static 4G reservation is replaced by a measured peak (~0.3-0.5 GiB
/// for the fork-server child) plus headroom, so the 16G aggregate budget can
/// scale to available cores.  The aggregate budget check and fail-closed host
/// memory preflight are unchanged.
pub const DEFAULT_PER_WORKER_MEMORY_GB: i64 = 1;
/// Headroom added to the measured per-worker peak before declaring the
/// per-worker reservation (512 MiB).
pub const DEFAULT_PER_WORKER_MEMORY_MARGIN_MB: i64 = 512;
pub const ALLOWED_EXTRA_MODULES: [&str; 1] = ["x25_bignum_defs"];

pub const FORBIDDEN_PATH_FRAGMENTS: [&str; 5] = [
    "/.bench/s2n-bignum/arm/proofs/",
    "/.bench/s2n-bignum/x86/proofs/",
    "/.bench/ml_files/",
    "/.bench/toplevel-thms/",
    "/proofs/",
];
pub const PROHIBITED_ENV_NAMES: [&str; 8] = [
    "LD_PRELOAD",
    "LD_AUDIT",
    "TEKMERION_PRELOADED_IMAGE",
    "TEKMERION_PRELOADED_IMAGE_PATH",
    "TEKMERION_PRELOADED_IMAGE_MARKER",
    "MONT_HELP_IMAGE",
    "MONT_HELP_PATH",
    "TEKMERION_DEV_IMAGE",
];
pub const PROHIBITED_ENV_TOKENS: [&str; 4] = [
    "TEKMERION_PRELOADED_IMAGE_MARKER_V1",
    "Marshal.from_string",
    "mont_help.image",
    "mont_help.ml",
];
pub const SHADOW_TOOL_NAMES: [&str; 27] = [
    "bash",
    "sh",
    "ocamlopt",
    "ocamlopt.byte",
    "ocamlfind",
    "camlp5r",
    "setsid",
    "flock",
    "sha256sum",
    "realpath",
    "mktemp",
    "dirname",
    "basename",
    "cp",
    "rm",
    "mkdir",
    "cat",
    "date",
    "ps",
    "tr",
    "sed",
    "grep",
    "chmod",
    "mv",
    "env",
    "readlink",
    "python3",
];

pub fn repo_root() -> PathBuf {
    sealed_clean_image::repo_root()
}

pub fn tools_dir() -> PathBuf {
    repo_root().join("tools")
}

pub fn h_default() -> PathBuf {
    sealed_clean_image::h_default()
}

pub fn g_default() -> PathBuf {
    sealed_clean_image::g_default()
}

pub fn sha256_bytes(data: &[u8]) -> String {
    sha256::hex(data)
}

pub fn sha256_file(path: &Path) -> Result<String, String> {
    sha256::hex_file(path)
}

pub fn resolve_path(path: &Path) -> PathBuf {
    let abs = if path.is_absolute() {
        path.to_path_buf()
    } else {
        std::env::current_dir()
            .map(|cwd| cwd.join(path))
            .unwrap_or_else(|_| path.to_path_buf())
    };
    fs::canonicalize(&abs).unwrap_or_else(|_| gov_util::normpath(&abs))
}

pub fn forbidden_path_error(path: &Path, label: &str) -> Option<String> {
    let raw = path.to_string_lossy().replace('\\', "/");
    let text = format!("/{}", raw.trim_start_matches('/'));
    for fragment in FORBIDDEN_PATH_FRAGMENTS {
        if text.contains(fragment) {
            return Some(format!(
                "forbidden-path:{label}:{}",
                fragment.trim_matches('/')
            ));
        }
    }
    None
}

fn trusted_hol_root() -> PathBuf {
    h_default()
}

pub fn environment_policy_error(env: &BTreeMap<String, String>) -> Option<String> {
    let mut keys: Vec<&String> = env.keys().collect();
    keys.sort();
    for name in keys {
        let value = env.get(name).cloned().unwrap_or_default();
        let prohibited_name = PROHIBITED_ENV_NAMES.contains(&name.as_str())
            || name.starts_with("TEKMERION_PRELOADED_IMAGE")
            || name.starts_with("MONT_HELP_")
            || name.starts_with("FDS_");
        if !value.is_empty() && prohibited_name {
            return Some(format!("prohibited-environment:{name}"));
        }
        for token in PROHIBITED_ENV_TOKENS {
            if value.contains(token) {
                return Some(format!("prohibited-environment-value:{token}"));
            }
        }
    }
    let h = trusted_hol_root();
    let trusted_ocamlpath = gov_util::realpath_string(&h.join("_opam/lib"));
    if let Some(ocamlpath) = env.get("OCAMLPATH") {
        if !ocamlpath.is_empty() {
            let resolved = gov_util::realpath_string(Path::new(ocamlpath));
            let raw_default = h.join("_opam/lib").to_string_lossy().to_string();
            if resolved != trusted_ocamlpath && ocamlpath != &raw_default {
                return Some(format!("prohibited-environment:OCAMLPATH:{ocamlpath}"));
            }
        }
    }
    let mut trusted_roots: Vec<String> = ["/usr", "/bin", "/sbin", "/lib", "/lib64"]
        .iter()
        .map(|p| gov_util::realpath_string(Path::new(p)))
        .collect();
    trusted_roots.push(gov_util::realpath_string(&h));
    if let Some(path_value) = env.get("PATH") {
        for raw in path_value.split(':') {
            if raw.is_empty() {
                continue;
            }
            let directory = Path::new(raw);
            if !directory.is_dir() {
                continue;
            }
            let resolved_dir = gov_util::realpath_string(directory);
            let trusted = trusted_roots.iter().any(|root| {
                resolved_dir == *root
                    || resolved_dir.starts_with(&format!("{}/", root.trim_end_matches('/')))
            });
            if trusted {
                continue;
            }
            let mut names = SHADOW_TOOL_NAMES.to_vec();
            names.sort();
            for name in names {
                let candidate = directory.join(name);
                if candidate.exists()
                    && candidate
                        .metadata()
                        .map(|m| m.permissions().mode() & 0o111 != 0)
                        .unwrap_or(false)
                {
                    return Some(format!("untrusted-path-shadow:{name}:{raw}"));
                }
            }
        }
    }
    None
}

pub fn environment_from_process() -> BTreeMap<String, String> {
    std::env::vars().collect()
}

pub fn identifier_policy_error(label: &str, value: &str) -> Option<String> {
    if value.is_empty() {
        return None;
    }
    let mut chars = value.chars();
    let first_ok = chars
        .next()
        .map(|c| c.is_ascii_alphabetic() || c == '_')
        .unwrap_or(false);
    let rest_ok = chars.all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '\'');
    if value.len() > 128 || !first_ok || !rest_ok {
        return Some(format!("invalid-{label}:{}", gov_util::py_repr(value)));
    }
    None
}

pub fn task_policy_error(task: &str) -> Option<String> {
    let valid = task.len() <= 256
        && task.split('.').count() == 3
        && task.split('.').all(|part| {
            !part.is_empty() && part.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
        });
    if !valid {
        return Some(format!("invalid-task-id:{}", gov_util::py_repr(task)));
    }
    None
}

fn u16_at(data: &[u8], offset: usize) -> u16 {
    u16::from_le_bytes([data[offset], data[offset + 1]])
}
fn u32_at(data: &[u8], offset: usize) -> u32 {
    u32::from_le_bytes([
        data[offset],
        data[offset + 1],
        data[offset + 2],
        data[offset + 3],
    ])
}
fn u64_at(data: &[u8], offset: usize) -> u64 {
    u64::from_le_bytes([
        data[offset],
        data[offset + 1],
        data[offset + 2],
        data[offset + 3],
        data[offset + 4],
        data[offset + 5],
        data[offset + 6],
        data[offset + 7],
    ])
}

pub fn object_policy_check(
    object_path: &Path,
    expected_object: &str,
    arch: &str,
) -> Option<String> {
    let data = match fs::read(object_path) {
        Ok(data) => data,
        Err(error) => return Some(format!("object-unreadable:{error}")),
    };
    if data.is_empty() {
        return Some("object-malformed:empty".to_string());
    }
    if data.len() < 64 {
        return Some(format!("object-malformed:truncated:{}", data.len()));
    }
    if &data[0..4] != b"\x7fELF" {
        return Some("object-malformed:magic".to_string());
    }
    if data[4] != 2 {
        return Some(format!("object-malformed:class:{}", data[4]));
    }
    if data[5] != 1 {
        return Some(format!("object-malformed:endianness:{}", data[5]));
    }
    if data[6] != 1 {
        return Some(format!("object-malformed:ident-version:{}", data[6]));
    }
    let e_type = u16_at(&data, 16);
    let e_machine = u16_at(&data, 18);
    let e_version = u32_at(&data, 20);
    let e_phoff = u64_at(&data, 32);
    let e_shoff = u64_at(&data, 40);
    let e_ehsize = u16_at(&data, 52);
    let e_phentsize = u16_at(&data, 54);
    let e_phnum = u16_at(&data, 56);
    let e_shentsize = u16_at(&data, 58);
    let e_shnum = u16_at(&data, 60);
    if e_type != 1 {
        return Some(format!("object-malformed:type:{e_type}"));
    }
    if e_version != 1 {
        return Some(format!("object-malformed:version:{e_version}"));
    }
    let expected_machine = match arch {
        "arm" => 183u16,
        "x86" => 62u16,
        other => return Some(format!("object-malformed:arch-unsupported:{other}")),
    };
    if e_machine != expected_machine {
        return Some(format!("object-malformed:arch:{arch}:machine={e_machine}"));
    }
    if e_ehsize != 64 {
        return Some(format!("object-malformed:ehsize:{e_ehsize}"));
    }
    if e_phnum != 0
        && (e_phentsize != 56
            || e_phoff as u128 + (e_phentsize as u128 * e_phnum as u128) > data.len() as u128)
    {
        return Some("object-malformed:program-table-out-of-bounds".to_string());
    }
    if e_shnum != 0
        && (e_shentsize != 64
            || e_shoff as u128 + (e_shentsize as u128 * e_shnum as u128) > data.len() as u128)
    {
        return Some("object-malformed:section-table-out-of-bounds".to_string());
    }
    let actual = sha256_bytes(&data);
    if !expected_object.is_empty() && actual != expected_object.to_lowercase() {
        return Some(format!(
            "object-digest-mismatch:{actual}:{}",
            expected_object.to_lowercase()
        ));
    }
    None
}

pub fn subprocess_env(h: &Path) -> BTreeMap<String, String> {
    let mut env: BTreeMap<String, String> = std::env::vars()
        .filter(|(key, _)| {
            !PROHIBITED_ENV_NAMES.contains(&key.as_str())
                && !key.starts_with("TEKMERION_PRELOADED_IMAGE")
                && !key.starts_with("MONT_HELP_")
                && !key.starts_with("FDS_")
        })
        .collect();
    let b = h.join("_opam/bin");
    env.insert("PATH".to_string(), format!("{}:/usr/bin:/bin", b.display()));
    env.insert(
        "CAML_LD_LIBRARY_PATH".to_string(),
        h.join("_opam/lib/stublibs").to_string_lossy().to_string(),
    );
    env.insert(
        "LD_LIBRARY_PATH".to_string(),
        format!(
            "{}:/usr/lib/x86_64-linux-gnu",
            h.join("_opam/lib/stublibs").display()
        ),
    );
    env.insert(
        "OCAMLPATH".to_string(),
        h.join("_opam/lib").to_string_lossy().to_string(),
    );
    env.insert("HOLLIGHT_DIR".to_string(), h.to_string_lossy().to_string());
    env
}

pub fn automatic_retry_decision(
    arch: &str,
    exec_ctor: &str,
    explicit_constructor: bool,
    transcript_text: &str,
) -> bool {
    !explicit_constructor
        && arch == "x86"
        && exec_ctor == "X86_MK_EXEC_RULE"
        && attempt_ledger::is_structural_mismatch(transcript_text)
}

pub fn ocaml_string(value: &str) -> String {
    let mut out = String::with_capacity(value.len() + 2);
    out.push('"');
    for ch in value.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            other => out.push(other),
        }
    }
    out.push('"');
    out
}

pub fn read_csv_row(path: &Path, task: &str) -> BTreeMap<String, String> {
    if !path.is_file() {
        return BTreeMap::new();
    }
    let Ok(text) = fs::read_to_string(path) else {
        return BTreeMap::new();
    };
    let rows = match crate::tools::csv::parse_dicts(&text) {
        Ok(rows) => rows,
        Err(_) => return BTreeMap::new(),
    };
    for row in rows {
        if row.get("task").map(|v| v.trim()) == Some(task) {
            return row;
        }
    }
    BTreeMap::new()
}

pub fn binding_lookup(
    task: &str,
    manifest: &Path,
    statement: &Path,
) -> Option<BTreeMap<String, String>> {
    let lines = sealed_capture_binding::lookup(
        task,
        &manifest.to_string_lossy(),
        Some(&statement.to_string_lossy()),
    )
    .ok()?;
    let mut out = BTreeMap::new();
    for line in lines {
        if let Some((key, value)) = line.split_once('=') {
            out.insert(key.to_string(), value.to_string());
        }
    }
    Some(out)
}

pub fn guard_check(
    task: &str,
    arch: &str,
    library_dir: &Path,
    object: &Path,
    statement: &Path,
    manifest: &Path,
    extra_modules: &[String],
) -> (i32, String, String) {
    let args = GuardArgs {
        task: task.to_string(),
        arch: arch.to_string(),
        library_dir: library_dir.to_path_buf(),
        object: object.to_string_lossy().to_string(),
        statement: statement.to_string_lossy().to_string(),
        manifest: manifest.to_string_lossy().to_string(),
        extra_modules: extra_modules.to_vec(),
        allow_preloaded_image_dev_corpus: false,
        repo_root: repo_root(),
    };
    library_trust_guard::evaluate_guard(&args)
}

pub fn extract_helper_slice() -> Result<String, String> {
    let path = repo_root().join("tools/w1_hol_capture.ml");
    let text = fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    let start = text
        .find("let canon s =")
        .ok_or_else(|| "missing helper slice start".to_string())?;
    let end = text
        .find("let report_closed")
        .ok_or_else(|| "missing helper slice end".to_string())?;
    Ok(text[start..end].to_string())
}

#[allow(clippy::too_many_arguments)]
pub fn generate_plugin_source(
    arch: &str,
    theorem: &str,
    statement_text: &str,
    answer_text: &str,
    mc_name: &str,
    trim_name: &str,
    exec_name: &str,
    exec_ctor: &str,
    object_abs: &str,
    setup_stub: &str,
    extra_modules: &[String],
    derive_inline: bool,
) -> Result<String, String> {
    let mut lines: Vec<String> = vec![
        "(* generated sealed-clean per-obligation plugin by tools/sealed_clean_capture.py; do not edit *)".to_string(),
        "open Hol_lib;;".to_string(),
        "open Hol_loader;;".to_string(),
        format!("open X25_prelude_{arch};;"),
        "open X25_defs;;".to_string(),
    ];
    for module in extra_modules {
        let mut chars = module.chars();
        let opened = match chars.next() {
            Some(first) => format!("{}{}", first.to_ascii_uppercase(), chars.as_str()),
            None => String::new(),
        };
        lines.push(format!("open {opened};;"));
    }
    lines.push(format!(
        "let () = Unix.putenv \"TEKMERION_CAPTURE_SETUP\" {};;",
        ocaml_string(setup_stub)
    ));
    lines.push(format!(
        "let {mc_name} = define_from_elf {} {};;",
        ocaml_string(mc_name),
        ocaml_string(object_abs)
    ));
    if !trim_name.is_empty() {
        lines.push(format!(
            "let {trim_name} = define_trimmed {} {mc_name};;",
            ocaml_string(trim_name)
        ));
        lines.push(format!("let {exec_name} = {exec_ctor} {trim_name};;"));
    } else {
        lines.push(format!("let {exec_name} = {exec_ctor} {mc_name};;"));
    }
    lines.push("let out = stdout;;".to_string());
    lines.push(extract_helper_slice()?);
    lines.push("let capture_goal : term =".to_string());
    lines.push(statement_text.to_string());
    lines.push(";;".to_string());
    if derive_inline {
        lines.push(
            "Printf.printf \"===EXPECTED=== %s\\n\" (sha256_hex (canon (string_of_term capture_goal)));;"
                .to_string(),
        );
    }
    lines.push("g capture_goal;;".to_string());
    lines.push("(try e (".to_string());
    lines.push(answer_text.to_string());
    lines.push(
        ") with exn -> (print_string \"===TACTIC EXCEPTION===\\n\"; print_string (Printexc.to_string exn); print_string \"\\n\"; p()));;"
            .to_string(),
    );
    lines.push("print_string \"===RESIDUAL===\\n\";;".to_string());
    lines.push(format!(
        "(try let (_,gl,_) = hd (p()) in if gl = [] then (print_string \"===CLOSED===\\n\"; report_structured {} capture_goal (top_thm())) else print_goalstack (p()) with _ -> ());;",
        ocaml_string(theorem)
    ));
    lines.push("print_string \"===END===\\n\";;".to_string());
    Ok(format!("{}\n", lines.join("\n")))
}

pub fn plugin_policy_check(
    plugin: &Path,
    expected_sha: &str,
    prohibited_tokens: &[String],
) -> Option<String> {
    if !plugin.is_file() {
        return Some("plugin-missing".to_string());
    }
    if fs::metadata(plugin).map(|m| m.len()).unwrap_or(0) == 0 {
        return Some("plugin-not-regular".to_string());
    }
    let data = match fs::read(plugin) {
        Ok(data) => data,
        Err(_) => return Some("plugin-missing".to_string()),
    };
    if sha256_bytes(&data) != expected_sha {
        return Some("plugin-sha256-mismatch".to_string());
    }
    for token in prohibited_tokens {
        if !token.is_empty() && data.windows(token.len()).any(|w| w == token.as_bytes()) {
            return Some(format!("prohibited-plugin-token:{token}"));
        }
    }
    None
}

pub fn meta_pin_check(image_dir: &Path, manifest_path: &Path, arch: &str) -> Option<String> {
    let _ = image_dir;
    let meta_path = repo_root()
        .join("research/sealed/sealed-clean")
        .join(format!("meta.{arch}.ml"));
    if !meta_path.is_file() {
        return Some(format!("committed-meta-missing:{}", meta_path.display()));
    }
    let manifest = match fs::read_to_string(manifest_path)
        .ok()
        .and_then(|t| py_json::parse(&t, ParseOptions::relaxed()).ok())
    {
        Some(doc) => doc,
        None => return Some(format!("committed-meta-missing:{}", meta_path.display())),
    };
    let text = fs::read_to_string(&meta_path).unwrap_or_default();
    let want_manifest = sha256_file(manifest_path).unwrap_or_default();
    let want_freeze = manifest
        .get("freeze_digest")
        .map(J::py_str)
        .unwrap_or_else(|| "None".to_string());
    if !text.contains(&format!("expected_manifest_sha256 = \"{want_manifest}\"")) {
        return Some(format!("meta-manifest-sha256-mismatch:{want_manifest}"));
    }
    if !text.contains(&format!("freeze_digest = \"{want_freeze}\"")) {
        return Some(format!("meta-freeze-digest-mismatch:{want_freeze}"));
    }
    None
}

fn run_capped_step(
    cap_sh: &Path,
    timeout: i64,
    cap: &str,
    argv: &[String],
    cwd: &Path,
    env: &BTreeMap<String, String>,
) -> (Option<i32>, String, String) {
    let mut cmd = Command::new(cap_sh);
    cmd.arg("--timeout")
        .arg(timeout.to_string())
        .arg(cap)
        .arg("--")
        .args(argv)
        .current_dir(cwd)
        .env_clear()
        .envs(env);
    match cmd.output() {
        Ok(output) => (
            output.status.code(),
            String::from_utf8_lossy(&output.stdout).into_owned(),
            String::from_utf8_lossy(&output.stderr).into_owned(),
        ),
        Err(error) => (Some(127), String::new(), format!("{error}")),
    }
}

pub fn build_cold_leader(
    image_dir: &Path,
    build_dir: &Path,
    arch: &str,
    cap: &str,
    timeout: i64,
) -> Result<(PathBuf, String), String> {
    let cold_main = tools_dir().join("sealed_clean_cold_main.ml");
    if !cold_main.is_file() {
        return Err(format!(
            "sealed_clean_capture: cold loader source missing: {}",
            cold_main.display()
        ));
    }
    let meta_src = repo_root()
        .join("research/sealed/sealed-clean")
        .join(format!("meta.{arch}.ml"));
    if !meta_src.is_file() {
        return Err(format!(
            "sealed_clean_capture: committed meta missing: {}",
            meta_src.display()
        ));
    }
    if build_dir.exists() {
        let _ = fs::remove_dir_all(build_dir);
    }
    fs::create_dir_all(build_dir).map_err(|e| format!("{}: {e}", build_dir.display()))?;
    fs::write(
        build_dir.join("sealed_clean_meta.ml"),
        fs::read(&meta_src).map_err(|e| format!("{}: {e}", meta_src.display()))?,
    )
    .map_err(|e| format!("{e}"))?;
    fs::write(
        build_dir.join("sealed_clean_cold_main.ml"),
        fs::read(&cold_main).map_err(|e| format!("{}: {e}", cold_main.display()))?,
    )
    .map_err(|e| format!("{e}"))?;
    let h = trusted_hol_root();
    let b = h.join("_opam/bin");
    let lib = image_dir.join("lib");
    let dl = h.join("_opam/lib/ocaml/dynlink/dynlink.cmxa");
    let env = subprocess_env(&h);
    let mut log_lines: Vec<String> = Vec::new();
    let steps: Vec<(&str, Vec<String>)> = vec![
        (
            "compile-meta",
            vec![
                b.join("ocamlopt.byte").to_string_lossy().to_string(),
                "-I".to_string(),
                h.to_string_lossy().to_string(),
                "-I".to_string(),
                lib.to_string_lossy().to_string(),
                "-I".to_string(),
                build_dir.to_string_lossy().to_string(),
                "-I".to_string(),
                "+unix".to_string(),
                "-c".to_string(),
                "sealed_clean_meta.ml".to_string(),
                "-w".to_string(),
                "-a".to_string(),
            ],
        ),
        (
            "compile-cold",
            vec![
                b.join("ocamlopt.byte").to_string_lossy().to_string(),
                "-I".to_string(),
                h.to_string_lossy().to_string(),
                "-I".to_string(),
                lib.to_string_lossy().to_string(),
                "-I".to_string(),
                build_dir.to_string_lossy().to_string(),
                "-I".to_string(),
                "+unix".to_string(),
                "-c".to_string(),
                "sealed_clean_cold_main.ml".to_string(),
                "-w".to_string(),
                "-a".to_string(),
            ],
        ),
        (
            "link-cold",
            vec![
                b.join("ocamlfind").to_string_lossy().to_string(),
                "ocamlopt".to_string(),
                "-package".to_string(),
                "zarith,unix".to_string(),
                "-linkpkg".to_string(),
                dl.to_string_lossy().to_string(),
                h.join("hol_lib.cmxa").to_string_lossy().to_string(),
                "-I".to_string(),
                h.to_string_lossy().to_string(),
                "-I".to_string(),
                lib.to_string_lossy().to_string(),
                "-I".to_string(),
                build_dir.to_string_lossy().to_string(),
                lib.join(format!("x25_prelude_{arch}.cmx"))
                    .to_string_lossy()
                    .to_string(),
                lib.join("x25_defs.cmx").to_string_lossy().to_string(),
                lib.join("x25_bignum_defs.cmx")
                    .to_string_lossy()
                    .to_string(),
                build_dir
                    .join("sealed_clean_meta.cmx")
                    .to_string_lossy()
                    .to_string(),
                build_dir
                    .join("sealed_clean_cold_main.cmx")
                    .to_string_lossy()
                    .to_string(),
                "-o".to_string(),
                build_dir
                    .join("sealed_clean_cold.exe")
                    .to_string_lossy()
                    .to_string(),
            ],
        ),
    ];
    for (label, argv) in steps {
        let (rc, out, err) = run_capped_step(
            &tools_dir().join("cap.sh"),
            timeout,
            cap,
            &argv,
            build_dir,
            &env,
        );
        let rc = rc.unwrap_or(127);
        log_lines.push(format!("# {label} rc={rc}\n{out}{err}"));
        if rc != 0 {
            let _ = fs::write(build_dir.join("cold.build.log"), log_lines.join(""));
            let tail: String = err
                .chars()
                .rev()
                .take(2000)
                .collect::<String>()
                .chars()
                .rev()
                .collect();
            return Err(format!(
                "sealed_clean_capture: cold loader {label} failed rc={rc}: {tail}"
            ));
        }
    }
    let _ = fs::write(build_dir.join("cold.build.log"), log_lines.join(""));
    let exe = build_dir.join("sealed_clean_cold.exe");
    if !exe.is_file() {
        return Err("sealed_clean_capture: cold loader build produced no executable".to_string());
    }
    let sha = sha256_file(&exe)?;
    Ok((exe, sha))
}

#[allow(clippy::too_many_arguments)]
pub fn build_plugin(
    image_dir: &Path,
    build_dir: &Path,
    arch: &str,
    theorem: &str,
    statement_path: &Path,
    object_abs: &str,
    answer_fed: &Path,
    mc_name: &str,
    trim_name: &str,
    exec_name: &str,
    exec_ctor: &str,
    setup_stub: &Path,
    extra_modules: &[String],
    derive_inline: bool,
    cap: &str,
    timeout: i64,
) -> Result<(PathBuf, String), String> {
    if build_dir.exists() {
        let _ = fs::remove_dir_all(build_dir);
    }
    fs::create_dir_all(build_dir).map_err(|e| format!("{}: {e}", build_dir.display()))?;
    let statement_text = fs::read_to_string(statement_path)
        .map_err(|e| format!("{}: {e}", statement_path.display()))?;
    let answer_text =
        fs::read_to_string(answer_fed).map_err(|e| format!("{}: {e}", answer_fed.display()))?;
    let source = generate_plugin_source(
        arch,
        theorem,
        &statement_text,
        &answer_text,
        mc_name,
        trim_name,
        exec_name,
        exec_ctor,
        object_abs,
        &setup_stub.to_string_lossy(),
        extra_modules,
        derive_inline,
    )?;
    let plugin_ml = build_dir.join("sealed_plugin.ml");
    fs::write(&plugin_ml, source).map_err(|e| format!("{}: {e}", plugin_ml.display()))?;
    let h = trusted_hol_root();
    let b = h.join("_opam/bin");
    let lib = image_dir.join("lib");
    let pp = format!(
        "camlp5r pa_lexer.cmo pa_extend.cmo q_MLast.cmo -I \"{}\" pa_j.cmo",
        h.display()
    );
    let env = subprocess_env(&h);
    let mut log_lines: Vec<String> = Vec::new();
    let steps: Vec<(&str, Vec<String>)> = vec![
        (
            "compile",
            vec![
                b.join("ocamlopt.byte").to_string_lossy().to_string(),
                "-pp".to_string(),
                pp,
                "-I".to_string(),
                h.to_string_lossy().to_string(),
                "-I".to_string(),
                lib.to_string_lossy().to_string(),
                "-I".to_string(),
                "+unix".to_string(),
                "-c".to_string(),
                "sealed_plugin.ml".to_string(),
                "-w".to_string(),
                "-a".to_string(),
            ],
        ),
        (
            "link",
            vec![
                b.join("ocamlopt").to_string_lossy().to_string(),
                "-shared".to_string(),
                "-I".to_string(),
                h.to_string_lossy().to_string(),
                "-I".to_string(),
                lib.to_string_lossy().to_string(),
                "-I".to_string(),
                "+unix".to_string(),
                "sealed_plugin.cmx".to_string(),
                "-o".to_string(),
                "sealed_plugin.cmxs".to_string(),
            ],
        ),
    ];
    for (label, argv) in steps {
        let (rc, out, err) = run_capped_step(
            &tools_dir().join("cap.sh"),
            timeout,
            cap,
            &argv,
            build_dir,
            &env,
        );
        let rc = rc.unwrap_or(127);
        log_lines.push(format!("# {label} rc={rc}\n{out}{err}"));
        if rc != 0 {
            let _ = fs::write(build_dir.join("plugin.build.log"), log_lines.join(""));
            let tail: String = err
                .chars()
                .rev()
                .take(2000)
                .collect::<String>()
                .chars()
                .rev()
                .collect();
            return Err(format!(
                "sealed_clean_capture: plugin {label} failed rc={rc}: {tail}"
            ));
        }
    }
    let _ = fs::write(build_dir.join("plugin.build.log"), log_lines.join(""));
    let plugin = build_dir.join("sealed_plugin.cmxs");
    if !plugin.is_file() {
        return Err("sealed_clean_capture: plugin build produced no .cmxs".to_string());
    }
    let sha = sha256_file(&plugin)?;
    Ok((plugin, sha))
}

pub fn available_memory_gb() -> Result<i64, String> {
    if let Ok(output) = Command::new("free").arg("-g").output() {
        if output.status.success() {
            let text = String::from_utf8_lossy(&output.stdout);
            for line in text.lines() {
                if line.starts_with("Mem:") {
                    if let Some(last) = line.split_whitespace().last() {
                        if let Ok(value) = last.parse::<i64>() {
                            return Ok(value);
                        }
                    }
                }
            }
        }
    }
    if let Ok(text) = fs::read_to_string("/proc/meminfo") {
        for line in text.lines() {
            if let Some(rest) = line.strip_prefix("MemAvailable:") {
                if let Some(token) = rest.split_whitespace().next() {
                    if let Ok(kb) = token.parse::<i64>() {
                        return Ok(kb / (1024 * 1024));
                    }
                }
            }
        }
    }
    Err("available-memory-unreadable".to_string())
}

pub fn available_cores() -> i64 {
    std::thread::available_parallelism()
        .map(|n| n.get() as i64)
        .unwrap_or(1)
        .max(1)
}

fn compute_worker_plan_inner(
    available_gb: i64,
    requested_workers: i64,
    memory_budget_gb: i64,
    per_worker_gb: i64,
    heavy_cap_gb: i64,
    hard_max_workers: i64,
    available_cores: Option<i64>,
) -> Result<J, String> {
    for (name, value) in [
        ("available_gb", available_gb),
        ("memory_budget_gb", memory_budget_gb),
        ("per_worker_gb", per_worker_gb),
        ("heavy_cap_gb", heavy_cap_gb),
        ("hard_max_workers", hard_max_workers),
    ] {
        if value <= 0 {
            return Err(format!("bad-{name}:{value}"));
        }
    }
    if requested_workers < 0 {
        return Err(format!("bad-requested-workers:{requested_workers}"));
    }
    if let Some(cores) = available_cores {
        if cores <= 0 {
            return Err(format!("bad-available-cores:{cores}"));
        }
    }
    if available_gb < 3 * heavy_cap_gb {
        return Err(format!(
            "insufficient-available-memory:available={available_gb}G requires>={}G for cap={heavy_cap_gb}G",
            3 * heavy_cap_gb
        ));
    }
    if available_gb < 3 * memory_budget_gb {
        return Err(format!(
            "insufficient-available-memory-for-budget:available={available_gb}G requires>={}G for budget={memory_budget_gb}G",
            3 * memory_budget_gb
        ));
    }
    let budget_workers = memory_budget_gb / per_worker_gb;
    if budget_workers < 1 {
        return Err("worker-budget-zero".to_string());
    }
    let memory_safe_workers = available_gb / (3 * per_worker_gb);
    if memory_safe_workers < 1 {
        return Err("memory-safe-workers-zero".to_string());
    }
    let core_workers = available_cores.map(|cores| cores.min(hard_max_workers));
    let mut limit = hard_max_workers
        .min(budget_workers)
        .min(memory_safe_workers);
    if let Some(core_workers) = core_workers {
        limit = limit.min(core_workers);
    }
    if requested_workers > 0 {
        limit = limit.min(requested_workers);
    }
    if limit < 1 {
        return Err("worker-limit-zero".to_string());
    }
    let mut members: Vec<(String, J)> = vec![
        ("available_gb".to_string(), J::int(available_gb)),
        ("requested_workers".to_string(), J::int(requested_workers)),
        ("max_workers".to_string(), J::int(limit)),
        ("memory_budget_gb".to_string(), J::int(memory_budget_gb)),
        (
            "memory_budget_mb".to_string(),
            J::int(memory_budget_gb * 1024),
        ),
        ("per_worker_gb".to_string(), J::int(per_worker_gb)),
        (
            "per_worker_memory_mb".to_string(),
            J::int(per_worker_gb * 1024),
        ),
        ("heavy_cap_gb".to_string(), J::int(heavy_cap_gb)),
        ("budget_workers".to_string(), J::int(budget_workers)),
        (
            "memory_safe_workers".to_string(),
            J::int(memory_safe_workers),
        ),
        ("hard_max_workers".to_string(), J::int(hard_max_workers)),
    ];
    if let (Some(cores), Some(core_workers)) = (available_cores, core_workers) {
        members.push(("available_cores".to_string(), J::int(cores)));
        members.push(("core_workers".to_string(), J::int(core_workers)));
    }
    Ok(J::obj(members))
}

pub fn compute_worker_plan(
    available_gb: i64,
    requested_workers: i64,
    memory_budget_gb: i64,
    per_worker_gb: i64,
    heavy_cap_gb: i64,
    hard_max_workers: i64,
) -> Result<J, String> {
    compute_worker_plan_inner(
        available_gb,
        requested_workers,
        memory_budget_gb,
        per_worker_gb,
        heavy_cap_gb,
        hard_max_workers,
        None,
    )
}

/// Host worker plan that additionally scales the bounded worker count to the
/// available CPU cores.  Total memory remains capped by the aggregate budget
/// divided by the per-worker reservation, and the fail-closed 3x available
/// memory preflight is unchanged.
pub fn compute_worker_plan_with_cores(
    available_gb: i64,
    available_cores: i64,
    requested_workers: i64,
    memory_budget_gb: i64,
    per_worker_gb: i64,
    heavy_cap_gb: i64,
    hard_max_workers: i64,
) -> Result<J, String> {
    compute_worker_plan_inner(
        available_gb,
        requested_workers,
        memory_budget_gb,
        per_worker_gb,
        heavy_cap_gb,
        hard_max_workers,
        Some(available_cores),
    )
}

// ---------------------------------------------------------------------------
// Fork-server protocol
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Default)]
pub struct Rec {
    pub fields: Vec<(String, String)>,
}

impl Rec {
    pub fn new(kind: &str) -> Self {
        Rec {
            fields: vec![("_kind".to_string(), kind.to_string())],
        }
    }
    pub fn get(&self, key: &str) -> Option<&str> {
        self.fields
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v.as_str())
    }
    pub fn set(&mut self, key: &str, value: impl Into<String>) {
        let value = value.into();
        if let Some((_, existing)) = self.fields.iter_mut().find(|(k, _)| k == key) {
            *existing = value;
        } else {
            self.fields.push((key.to_string(), value));
        }
    }
    pub fn to_j(&self) -> J {
        J::obj(
            self.fields
                .iter()
                .map(|(k, v)| (k.clone(), J::str(v.clone())))
                .collect::<Vec<_>>(),
        )
    }
    pub fn py_repr(&self) -> String {
        format!(
            "{{{}}}",
            self.fields
                .iter()
                .map(|(k, v)| format!("{}: {}", gov_util::py_repr(k), gov_util::py_repr(v)))
                .collect::<Vec<_>>()
                .join(", ")
        )
    }
}

fn fields_from_tokens(line: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for token in line.split(' ') {
        if let Some((k, v)) = token.split_once('=') {
            out.push((k.to_string(), v.to_string()));
        }
    }
    out
}

pub fn parse_reply_lines(text: &str) -> Vec<Rec> {
    let mut records = Vec::new();
    for raw in text.lines() {
        let line = raw.trim();
        if line.is_empty() {
            continue;
        }
        if let Some(rest) = line.strip_prefix("RESULT ") {
            let mut rec = Rec::new("RESULT");
            rec.fields.extend(fields_from_tokens(rest));
            records.push(rec);
        } else if let Some(rest) = line.strip_prefix("REFUSED ") {
            let mut rec = Rec::new("REFUSED");
            let mut body = rest.trim();
            if let Some(stripped) = body.strip_prefix("reason=") {
                body = stripped;
            }
            rec.set("reason", body);
            records.push(rec);
        } else if let Some(rest) = line.strip_prefix("BATCH_BEGIN ") {
            let mut rec = Rec::new("BATCH_BEGIN");
            rec.fields.extend(fields_from_tokens(rest));
            records.push(rec);
        } else if let Some(rest) = line.strip_prefix("BATCH_END ") {
            let mut rec = Rec::new("BATCH_END");
            rec.fields.extend(fields_from_tokens(rest));
            records.push(rec);
        } else {
            let mut rec = Rec::new("UNKNOWN");
            rec.set("raw", line);
            records.push(rec);
        }
    }
    records
}

pub fn encode_request_fields(fields: &[(String, String)]) -> Result<Vec<u8>, String> {
    let mut lines = Vec::new();
    for (k, v) in fields {
        if v.contains('\n') || v.contains('\r') || v.contains('\0') {
            return Err(format!("newline-in-request-value:{k}"));
        }
        lines.push(format!("{k}={v}"));
    }
    lines.push("END".to_string());
    lines.push(String::new());
    Ok(lines.join("\n").into_bytes())
}

fn read_until_eof(stream: &mut UnixStream) -> String {
    let mut buf = Vec::new();
    let mut chunk = [0u8; 65536];
    loop {
        match stream.read(&mut chunk) {
            Ok(0) => break,
            Ok(n) => buf.extend_from_slice(&chunk[..n]),
            Err(_) => break,
        }
    }
    String::from_utf8_lossy(&buf).trim().to_string()
}

pub fn send_request(
    socket_path: &Path,
    fields: &[(String, String)],
    timeout_s: i64,
) -> Result<Rec, String> {
    let payload = encode_request_fields(fields)?;
    let mut stream = UnixStream::connect(socket_path)
        .map_err(|e| format!("cannot connect {}: {e}", socket_path.display()))?;
    let _ = stream.set_read_timeout(Some(Duration::from_secs(timeout_s.max(1) as u64)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(timeout_s.max(1) as u64)));
    stream
        .write_all(&payload)
        .map_err(|e| format!("write failed: {e}"))?;
    let reply = read_until_eof(&mut stream);
    drop(stream);
    let records = parse_reply_lines(&reply);
    if records.len() == 1 {
        return Ok(records.into_iter().next().unwrap());
    }
    if records.is_empty() {
        let mut rec = Rec::new("UNKNOWN");
        rec.set("raw", reply);
        return Ok(rec);
    }
    let mut rec = records.into_iter().next().unwrap();
    rec.set("raw", reply);
    Ok(rec)
}

pub fn send_batch_request(
    socket_path: &Path,
    batch_id: &str,
    jobs: &[Vec<(String, String)>],
    timeout_s: i64,
) -> Result<J, String> {
    if jobs.is_empty() {
        return Ok(Rec {
            fields: vec![
                ("_kind".to_string(), "REFUSED".to_string()),
                ("reason".to_string(), "empty-batch".to_string()),
            ],
        }
        .to_j());
    }
    let mut fields: Vec<(String, String)> = vec![
        ("batch".to_string(), "1".to_string()),
        ("batch_id".to_string(), batch_id.to_string()),
        ("job_count".to_string(), jobs.len().to_string()),
    ];
    for (idx, job) in jobs.iter().enumerate() {
        for (key, value) in job {
            fields.push((format!("job.{idx}.{key}"), value.clone()));
        }
    }
    let payload = encode_request_fields(&fields)?;
    let mut stream = UnixStream::connect(socket_path)
        .map_err(|e| format!("cannot connect {}: {e}", socket_path.display()))?;
    let _ = stream.set_read_timeout(Some(Duration::from_secs(timeout_s.max(1) as u64)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(timeout_s.max(1) as u64)));
    stream
        .write_all(&payload)
        .map_err(|e| format!("write failed: {e}"))?;
    let reply = read_until_eof(&mut stream);
    drop(stream);
    let records = parse_reply_lines(&reply);
    if records.is_empty() {
        let mut rec = Rec::new("UNKNOWN");
        rec.set("raw", reply);
        return Ok(rec.to_j());
    }
    if records[0].get("_kind") == Some("REFUSED") {
        let mut rec = records[0].clone();
        rec.set("raw", reply);
        return Ok(rec.to_j());
    }
    if records[0].get("_kind") != Some("BATCH_BEGIN") {
        let mut rec = Rec::new("UNKNOWN");
        rec.set("raw", reply);
        return Ok(rec.to_j());
    }
    let mut results: Vec<J> = Vec::new();
    let mut end_rec: Option<Rec> = None;
    for rec in records.into_iter().skip(1) {
        match rec.get("_kind") {
            Some("RESULT") => results.push(rec.to_j()),
            Some("BATCH_END") => {
                end_rec = Some(rec);
                break;
            }
            _ => {}
        }
    }
    let begin = records_begin(&reply);
    Ok(J::obj([
        ("_kind", J::str("BATCH")),
        ("batch_id", J::str(batch_id.to_string())),
        ("begin", begin),
        ("results", J::Arr(results)),
        (
            "end",
            end_rec
                .map(|r| r.to_j())
                .unwrap_or(J::obj(Vec::<(String, J)>::new())),
        ),
        ("raw", J::str(reply)),
    ]))
}

fn records_begin(reply: &str) -> J {
    for rec in parse_reply_lines(reply) {
        if rec.get("_kind") == Some("BATCH_BEGIN") {
            return rec.to_j();
        }
    }
    J::obj(Vec::<(String, J)>::new())
}

pub struct ServerProc {
    pub child: std::process::Child,
    pub log_path: PathBuf,
    pub ready_wall: Option<f64>,
    pub ready_fields: BTreeMap<String, String>,
    pub pid: u32,
}

impl ServerProc {
    pub fn terminate(&mut self) {
        let pid = self.child.id() as i32;
        unsafe {
            libc::kill(pid, libc::SIGTERM);
        }
        let deadline = Instant::now() + Duration::from_secs(10);
        loop {
            match self.child.try_wait() {
                Ok(Some(_)) => return,
                Ok(None) if Instant::now() < deadline => {
                    std::thread::sleep(Duration::from_millis(50));
                }
                _ => {
                    let _ = self.child.kill();
                    let _ = self.child.wait();
                    return;
                }
            }
        }
    }
}

pub struct StartServerOptions<'a> {
    pub image_dir: &'a Path,
    pub server_bin: &'a Path,
    pub socket_path: &'a Path,
    pub log_path: &'a Path,
    pub timeout_s: i64,
    pub pass_fds: Vec<i32>,
    pub env: Option<BTreeMap<String, String>>,
    pub max_workers: Option<i64>,
    pub memory_budget_mb: Option<i64>,
    pub per_worker_memory_mb: Option<i64>,
}

pub fn start_server(opts: StartServerOptions<'_>) -> Result<ServerProc, String> {
    let _ = fs::remove_file(opts.socket_path);
    if let Some(parent) = opts.log_path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let log_file = fs::File::create(opts.log_path)
        .map_err(|e| format!("cannot create {}: {e}", opts.log_path.display()))?;
    let log_for_child = log_file.try_clone().map_err(|e| format!("{e}"))?;
    let mut argv: Vec<String> = vec![
        opts.server_bin.to_string_lossy().to_string(),
        "--image".to_string(),
        opts.image_dir.to_string_lossy().to_string(),
        "--socket".to_string(),
        opts.socket_path.to_string_lossy().to_string(),
    ];
    if let Some(v) = opts.max_workers {
        argv.push("--max-workers".to_string());
        argv.push(v.to_string());
    }
    if let Some(v) = opts.memory_budget_mb {
        argv.push("--memory-budget-mb".to_string());
        argv.push(v.to_string());
    }
    if let Some(v) = opts.per_worker_memory_mb {
        argv.push("--per-worker-memory-mb".to_string());
        argv.push(v.to_string());
    }
    let mut cmd = Command::new(&argv[0]);
    cmd.args(&argv[1..])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::from(log_for_child));
    if let Some(env) = &opts.env {
        cmd.env_clear().envs(env);
    }
    let pass_fds = opts.pass_fds.clone();
    if !pass_fds.is_empty() {
        use std::os::unix::process::CommandExt;
        unsafe {
            cmd.pre_exec(move || {
                for fd in &pass_fds {
                    let flags = libc::fcntl(*fd, libc::F_GETFD);
                    if flags >= 0 {
                        libc::fcntl(*fd, libc::F_SETFD, flags & !libc::FD_CLOEXEC);
                    }
                }
                Ok(())
            });
        }
    }
    let t0 = Instant::now();
    let child = cmd
        .spawn()
        .map_err(|e| format!("sealed_clean_capture: cannot start server {}: {e}", argv[0]))?;
    let pid = child.id();
    drop(log_file);
    let deadline = t0 + Duration::from_secs(opts.timeout_s.max(1) as u64);
    let mut ready = false;
    let mut proc = ServerProc {
        child,
        log_path: opts.log_path.to_path_buf(),
        ready_wall: None,
        ready_fields: BTreeMap::new(),
        pid,
    };
    while Instant::now() < deadline {
        if let Ok(Some(_)) = proc.child.try_wait() {
            break;
        }
        if opts.socket_path.exists() {
            let text = fs::read_to_string(opts.log_path).unwrap_or_default();
            if text.contains("SEALED_CLEAN_SERVER_READY") {
                ready = true;
                break;
            }
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    let ready_wall = t0.elapsed().as_secs_f64();
    if !ready {
        let _ = proc.child.try_wait();
        proc.terminate();
        let log_text = fs::read_to_string(opts.log_path).unwrap_or_default();
        let tail: String = log_text
            .chars()
            .rev()
            .take(2000)
            .collect::<String>()
            .chars()
            .rev()
            .collect();
        return Err(format!(
            "sealed_clean_capture: fork server did not become ready rc={:?} wall={ready_wall:.3}s log={tail}",
            proc.child.try_wait().ok().flatten().and_then(|s| s.code())
        ));
    }
    proc.ready_wall = Some(ready_wall);
    let log_text = fs::read_to_string(opts.log_path).unwrap_or_default();
    for line in log_text.lines() {
        if line.contains("SEALED_CLEAN_SERVER_READY") {
            let mut fields = BTreeMap::new();
            for token in line.split(' ') {
                if let Some((k, v)) = token.split_once('=') {
                    fields.insert(k.to_string(), v.to_string());
                }
            }
            proc.ready_fields = fields;
            break;
        }
    }
    Ok(proc)
}

pub fn replace_once(text: &str, old: &str, new: &str, what: &str) -> Result<String, String> {
    let count = text.matches(old).count();
    if count != 1 {
        return Err(format!(
            "sealed_clean_capture: instrumentation expected 1 occurrence for {what}, got {count}"
        ));
    }
    Ok(text.replacen(old, new, 1))
}

// ---------------------------------------------------------------------------
// CLI
// ---------------------------------------------------------------------------

struct Args {
    task: String,
    arch: String,
    statement: String,
    statement_from_problems: String,
    object: String,
    answer: String,
    library_dir: String,
    extra_module: Vec<String>,
    image_dir: String,
    mode: String,
    cold_bin: String,
    server_bin: String,
    server_socket: String,
    server_log: String,
    exec_ctor: String,
    mc_name: String,
    exec_name: String,
    expected_statements: String,
    artifact_bindings: String,
    sealed_manifest: String,
    adjudicator: String,
    cap: String,
    timeout: i64,
    workdir: String,
    keep_workdir: bool,
    build_only: bool,
    plan_out: String,
}

fn parse_args(argv: &[String]) -> Result<Args, String> {
    let root = repo_root();
    let mut args = Args {
        task: String::new(),
        arch: String::new(),
        statement: String::new(),
        statement_from_problems: String::new(),
        object: String::new(),
        answer: String::new(),
        library_dir: String::new(),
        extra_module: Vec::new(),
        image_dir: String::new(),
        mode: "fork".to_string(),
        cold_bin: String::new(),
        server_bin: String::new(),
        server_socket: String::new(),
        server_log: String::new(),
        exec_ctor: String::new(),
        mc_name: String::new(),
        exec_name: String::new(),
        expected_statements: root
            .join("research/axis-a/expected-statements.csv")
            .to_string_lossy()
            .to_string(),
        artifact_bindings: root
            .join("research/axis-a/artifact-bindings.csv")
            .to_string_lossy()
            .to_string(),
        sealed_manifest: root
            .join("research/sealed/population2/harness-manifest.json")
            .to_string_lossy()
            .to_string(),
        adjudicator: std::env::var("TEKMERION_ADJUDICATOR").unwrap_or_else(|_| {
            root.join("target/debug/adjudicate")
                .to_string_lossy()
                .to_string()
        }),
        cap: CAP_DEFAULT.to_string(),
        timeout: 300,
        workdir: String::new(),
        keep_workdir: false,
        build_only: false,
        plan_out: String::new(),
    };
    let mut i = 0usize;
    while i < argv.len() {
        let key = argv[i].as_str();
        let mut take = || -> Result<String, String> {
            if i + 1 >= argv.len() {
                return Err(format!("argument {key}: expected one argument"));
            }
            let value = argv[i + 1].clone();
            i += 2;
            Ok(value)
        };
        match key {
            "--task" => args.task = take()?,
            "--arch" => args.arch = take()?,
            "--statement" => args.statement = take()?,
            "--statement-from-problems" => args.statement_from_problems = take()?,
            "--object" => args.object = take()?,
            "--answer" => args.answer = take()?,
            "--library-dir" => args.library_dir = take()?,
            "--extra-module" => args.extra_module.push(take()?),
            "--image-dir" => args.image_dir = take()?,
            "--mode" => args.mode = take()?,
            "--cold-bin" => args.cold_bin = take()?,
            "--server-bin" => args.server_bin = take()?,
            "--server-socket" => args.server_socket = take()?,
            "--server-log" => args.server_log = take()?,
            "--exec-ctor" => args.exec_ctor = take()?,
            "--mc-name" => args.mc_name = take()?,
            "--exec-name" => args.exec_name = take()?,
            "--expected-statements" => args.expected_statements = take()?,
            "--artifact-bindings" => args.artifact_bindings = take()?,
            "--sealed-manifest" => args.sealed_manifest = take()?,
            "--adjudicator" => args.adjudicator = take()?,
            "--cap" => args.cap = take()?,
            "--timeout" => {
                let v = take()?;
                args.timeout = v
                    .parse()
                    .map_err(|_| format!("argument --timeout: invalid int value: '{v}'"))?;
            }
            "--workdir" => args.workdir = take()?,
            "--keep-workdir" => {
                args.keep_workdir = true;
                i += 1;
            }
            "--build-only" => {
                args.build_only = true;
                i += 1;
            }
            "--plan-out" => args.plan_out = take()?,
            "-h" | "--help" => {
                println!("usage: sealed_clean_capture --task TASK --arch {{arm,x86}} --image-dir DIR ...");
                std::process::exit(0);
            }
            other => return Err(format!("unrecognized arguments: {other}")),
        }
    }
    let required = [
        ("--task", &args.task),
        ("--arch", &args.arch),
        ("--image-dir", &args.image_dir),
    ];
    for (flag, value) in required {
        if value.is_empty() {
            return Err(format!("the following arguments are required: {flag}"));
        }
    }
    if args.arch != "arm" && args.arch != "x86" {
        return Err(format!(
            "argument --arch: invalid choice: '{}' (choose from 'arm', 'x86')",
            args.arch
        ));
    }
    if args.mode != "fork" && args.mode != "cold" {
        return Err(format!(
            "argument --mode: invalid choice: '{}' (choose from 'fork', 'cold')",
            args.mode
        ));
    }
    Ok(args)
}

pub fn run_cli(argv: &[String]) -> i32 {
    let args = match parse_args(argv) {
        Ok(args) => args,
        Err(message) => {
            eprintln!("sealed_clean_capture: error: {message}");
            return 2;
        }
    };
    let root = repo_root();

    if let Some(err) = environment_policy_error(&environment_from_process()) {
        eprintln!("sealed_clean_capture: refused: {err}");
        return 3;
    }
    if let Some(err) = task_policy_error(&args.task) {
        eprintln!("sealed_clean_capture: refused: {err}");
        return 2;
    }
    for (label, value) in [
        ("mc-name", args.mc_name.as_str()),
        ("exec-name", args.exec_name.as_str()),
    ] {
        if let Some(err) = identifier_policy_error(label, value) {
            eprintln!("sealed_clean_capture: refused: {err}");
            return 2;
        }
    }
    if !args.exec_ctor.is_empty()
        && !matches!(
            (args.arch.as_str(), args.exec_ctor.as_str()),
            ("arm", "ARM_MK_EXEC_RULE")
                | ("x86", "X86_MK_EXEC_RULE")
                | ("x86", "X86_MK_CORE_EXEC_RULE")
        )
    {
        eprintln!(
            "sealed_clean_capture: refused: invalid exec ctor {}",
            args.exec_ctor
        );
        return 2;
    }

    let image_dir = resolve_path(Path::new(&args.image_dir));
    let manifest_path = image_dir.join("manifest.json");
    if !manifest_path.is_file() {
        eprintln!("sealed_clean_capture: refused: sealed-clean image manifest missing");
        return 3;
    }
    let image_manifest = match fs::read_to_string(&manifest_path)
        .ok()
        .and_then(|t| py_json::parse(&t, ParseOptions::relaxed()).ok())
    {
        Some(doc) => doc,
        None => {
            eprintln!("sealed_clean_capture: refused: sealed-clean image manifest unreadable");
            return 3;
        }
    };
    if image_manifest.get("arch").and_then(J::as_str) != Some(args.arch.as_str()) {
        eprintln!("sealed_clean_capture: refused: image arch mismatch");
        return 3;
    }
    let mut extra_modules: Vec<String> = Vec::new();
    for module in &args.extra_module {
        if !ALLOWED_EXTRA_MODULES.contains(&module.as_str()) {
            eprintln!(
                "sealed_clean_capture: refused: extra-module '{module}' is not in the sealed-clean allowlist (Mont_help/Dev_moduli can never be loaded in sealed-clean mode)"
            );
            return 3;
        }
        extra_modules.push(module.clone());
    }
    let server_bin = if !args.server_bin.is_empty() {
        resolve_path(Path::new(&args.server_bin))
    } else {
        resolve_path(
            &image_dir
                .parent()
                .unwrap_or(Path::new("/"))
                .join("bin/sealed_clean_server.exe"),
        )
    };
    if args.mode == "fork" && args.server_socket.is_empty() && !server_bin.is_file() {
        eprintln!(
            "sealed_clean_capture: refused: server missing {}",
            server_bin.display()
        );
        return 3;
    }
    let adjudicator = resolve_path(Path::new(&args.adjudicator));
    let executable = adjudicator
        .metadata()
        .map(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
        .unwrap_or(false);
    if !executable {
        eprintln!(
            "sealed_clean_capture: refused: adjudicator missing {}",
            adjudicator.display()
        );
        return 6;
    }

    let task = args.task.clone();
    let theorem = task.rsplit('.').next().unwrap_or(&task).to_string();
    let base = task.split('.').nth(1).unwrap_or(&task).to_string();
    let mut statement_arg = args.statement.clone();
    if !args.statement_from_problems.is_empty() {
        if !statement_arg.is_empty() {
            eprintln!("sealed_clean_capture: use --statement or --statement-from-problems");
            return 2;
        }
        let problems = PathBuf::from(&args.statement_from_problems);
        if !problems.is_file() {
            eprintln!(
                "sealed_clean_capture: problems not found: {}",
                problems.display()
            );
            return 2;
        }
        let data = match fs::read_to_string(&problems)
            .ok()
            .and_then(|t| py_json::parse(&t, ParseOptions::relaxed()).ok())
        {
            Some(doc) => doc,
            None => return 2,
        };
        let entry = data.get(&task);
        let query = entry
            .and_then(|e| {
                if e.as_obj().is_some() {
                    e.get("query")
                } else {
                    None
                }
            })
            .and_then(J::as_str)
            .map(|s| s.to_string());
        let Some(query) = query else {
            eprintln!("sealed_clean_capture: no query for {task}");
            return 2;
        };
        let workdir_guess = if !args.workdir.is_empty() {
            resolve_path(Path::new(&args.workdir))
        } else {
            root.join(".bench/sealed_clean_capture").join(&task)
        };
        let _ = fs::create_dir_all(&workdir_guess);
        let extracted = workdir_guess.join("statement.extracted");
        if let Err(error) = fs::write(&extracted, query) {
            eprintln!("sealed_clean_capture: {error}");
            return 2;
        }
        statement_arg = extracted.to_string_lossy().to_string();
    }
    if statement_arg.is_empty() {
        eprintln!("sealed_clean_capture: statement required");
        return 2;
    }
    let statement_abs = resolve_path(Path::new(&statement_arg));
    if let Some(err) = forbidden_path_error(&statement_abs, "statement") {
        eprintln!("sealed_clean_capture: refused: {err}");
        return 3;
    }
    if !statement_abs.is_file() {
        eprintln!(
            "sealed_clean_capture: statement not found: {}",
            statement_abs.display()
        );
        return 2;
    }
    if args.answer.is_empty() {
        eprintln!("sealed_clean_capture: --answer required");
        return 2;
    }
    let answer_path = resolve_path(Path::new(&args.answer));
    if let Some(err) = forbidden_path_error(&answer_path, "answer") {
        eprintln!("sealed_clean_capture: refused: {err}");
        return 3;
    }
    if !answer_path.is_file() {
        eprintln!(
            "sealed_clean_capture: answer not found: {}",
            answer_path.display()
        );
        return 2;
    }

    let sealed_manifest = resolve_path(Path::new(&args.sealed_manifest));
    let expected_csv = resolve_path(Path::new(&args.expected_statements));
    let artifacts_csv = resolve_path(Path::new(&args.artifact_bindings));
    let obj_row = read_csv_row(&artifacts_csv, &task);
    let exp_row = read_csv_row(&expected_csv, &task);
    let mut expected = exp_row
        .get("expected_statement_sha256")
        .map(|s| s.trim().to_lowercase())
        .unwrap_or_default();
    let mut expected_source = if expected.is_empty() {
        "none".to_string()
    } else {
        "expected-statements.csv".to_string()
    };
    let mut expected_object = obj_row
        .get("object_sha256")
        .map(|s| s.trim().to_lowercase())
        .unwrap_or_default();
    let mut object_arg = if !args.object.is_empty() {
        args.object.clone()
    } else {
        obj_row.get("object_path").cloned().unwrap_or_default()
    };
    let mut derive_inline = 0i64;
    let mut manifest_statement = String::new();
    if expected.is_empty() || expected_object.is_empty() {
        if let Some(binding) = binding_lookup(&task, &sealed_manifest, &statement_abs) {
            if expected.is_empty() {
                derive_inline = 1;
                expected_source = "sealed-manifest (conclusion derived in capture)".to_string();
                manifest_statement = binding.get("statement_sha256").cloned().unwrap_or_default();
                let actual = sha256_file(&statement_abs).unwrap_or_default();
                if binding.get("statement_sha256").map(|s| s.as_str()) != Some(actual.as_str()) {
                    eprintln!(
                        "sealed_clean_capture: refused: statement digest does not match sealed manifest"
                    );
                    return 4;
                }
            }
            if expected_object.is_empty() {
                expected_object = binding.get("object_sha256").cloned().unwrap_or_default();
            }
        }
    }
    if expected.is_empty() && derive_inline == 0 {
        eprintln!("sealed_clean_capture: refused: no expected statement digest");
        return 4;
    }
    if expected_object.is_empty() {
        eprintln!("sealed_clean_capture: refused: no expected object digest");
        return 4;
    }
    if object_arg.is_empty() {
        eprintln!("sealed_clean_capture: refused: no object path");
        return 4;
    }
    let object_path = if Path::new(&object_arg).is_absolute() {
        resolve_path(Path::new(&object_arg))
    } else {
        resolve_path(&root.join(&object_arg))
    };
    if let Some(err) = forbidden_path_error(&object_path, "object") {
        eprintln!("sealed_clean_capture: refused: {err}");
        return 3;
    }
    if !object_path.is_file() {
        eprintln!(
            "sealed_clean_capture: object not found: {}",
            object_path.display()
        );
        return 2;
    }
    if let Some(err) = object_policy_check(&object_path, &expected_object, &args.arch) {
        eprintln!("sealed_clean_capture: refused: {err}");
        return 3;
    }
    let object_abs = object_path.to_string_lossy().to_string();

    let library_dir = if !args.library_dir.is_empty() {
        resolve_path(Path::new(&args.library_dir))
    } else {
        resolve_path(&image_dir.join("lib"))
    };
    if !library_dir.is_dir() {
        eprintln!(
            "sealed_clean_capture: refused: library dir missing: {}",
            library_dir.display()
        );
        return 3;
    }
    let mut image_files: BTreeMap<String, String> = BTreeMap::new();
    if let Some(items) = image_manifest.get("image_files").and_then(J::as_arr) {
        for rec in items {
            let path = rec
                .get("path")
                .and_then(J::as_str)
                .unwrap_or("")
                .to_string();
            let sha = rec
                .get("sha256")
                .and_then(J::as_str)
                .unwrap_or("")
                .to_string();
            image_files.insert(path, sha);
        }
    }
    let mut needed: Vec<String> = vec![
        format!("x25_prelude_{}.ml", args.arch),
        format!("x25_prelude_{}.cmi", args.arch),
        format!("x25_prelude_{}.cmx", args.arch),
        format!("x25_prelude_{}.o", args.arch),
        "x25_defs.ml".to_string(),
        "x25_defs.cmi".to_string(),
        "x25_defs.cmx".to_string(),
        "x25_defs.o".to_string(),
    ];
    for module in &extra_modules {
        needed.push(format!("{module}.ml"));
        needed.push(format!("{module}.cmi"));
        needed.push(format!("{module}.cmx"));
        needed.push(format!("{module}.o"));
    }
    for name in &needed {
        let want = image_files.get(&format!("lib/{name}")).cloned();
        let Some(want) = want else {
            eprintln!("sealed_clean_capture: refused: file not allowlisted: {name}");
            return 3;
        };
        let path = library_dir.join(name);
        if !path.is_file() || sha256_file(&path).unwrap_or_default() != want {
            eprintln!(
                "sealed_clean_capture: refused: library file digest mismatch: {}",
                path.display()
            );
            return 3;
        }
    }
    let (guard_rc, guard_out, guard_err) = guard_check(
        &task,
        &args.arch,
        &library_dir,
        &object_path,
        &statement_abs,
        &sealed_manifest,
        &extra_modules,
    );
    if guard_rc != 0 {
        print!("{guard_out}");
        eprint!("{guard_err}");
        eprintln!("sealed_clean_capture: refused: library trust guard rejected library");
        return 3;
    }
    print!("{guard_out}");

    let upstream = root
        .join(".bench/s2n-bignum")
        .join(&args.arch)
        .join("proofs")
        .join(format!("{base}.ml"));
    let h = trusted_hol_root();
    for d in [
        library_dir.clone(),
        image_dir.join("lib"),
        h.clone(),
        h.join("_opam/lib"),
    ] {
        let rd = resolve_path(&d);
        let up_abs = if upstream.is_absolute() {
            upstream.clone()
        } else {
            std::env::current_dir()
                .map(|c| c.join(&upstream))
                .unwrap_or_else(|_| upstream.clone())
        };
        let rel = gov_util::realpath_string(&up_abs);
        let rd_s = gov_util::realpath_string(&rd);
        if rel == rd_s || rel.starts_with(&format!("{}/", rd_s.trim_end_matches('/'))) {
            eprintln!(
                "sealed_clean_capture: refused: upstream proof reachable under {}",
                rd.display()
            );
            return 3;
        }
        for cand in [
            d.join(format!("{base}.ml")),
            d.join(format!("{base}.cmx")),
            d.join(format!("{base}.cmi")),
            d.join("proofs").join(format!("{base}.ml")),
            d.join(&args.arch).join("proofs").join(format!("{base}.ml")),
        ] {
            if cand.exists() {
                eprintln!(
                    "sealed_clean_capture: refused: upstream proof module reachable: {}",
                    cand.display()
                );
                return 3;
            }
        }
    }

    let mut exec_ctor;
    let mut trim_name = String::new();
    let mut object_const;
    let mc_name;
    if args.arch == "arm" {
        mc_name = if args.mc_name.is_empty() {
            format!("{base}_mc")
        } else {
            args.mc_name.clone()
        };
        exec_ctor = "ARM_MK_EXEC_RULE".to_string();
        object_const = mc_name.clone();
    } else {
        mc_name = if args.mc_name.is_empty() {
            if theorem.contains("WINDOWS") {
                format!("{base}_windows_mc")
            } else {
                format!("{base}_mc")
            }
        } else {
            args.mc_name.clone()
        };
        trim_name = if mc_name.ends_with("_mc") {
            format!("{}_tmc", &mc_name[..mc_name.len() - 3])
        } else {
            format!("{mc_name}_tmc")
        };
        exec_ctor = "X86_MK_EXEC_RULE".to_string();
        object_const = trim_name.clone();
    }
    let default_exec_ctor = exec_ctor.clone();
    let explicit_constructor = !args.exec_ctor.is_empty();
    if explicit_constructor {
        if !matches!(
            (args.arch.as_str(), args.exec_ctor.as_str()),
            ("arm", "ARM_MK_EXEC_RULE")
                | ("x86", "X86_MK_EXEC_RULE")
                | ("x86", "X86_MK_CORE_EXEC_RULE")
        ) {
            eprintln!(
                "sealed_clean_capture: refused: invalid exec ctor {}",
                args.exec_ctor
            );
            return 2;
        }
        exec_ctor = args.exec_ctor.clone();
    }
    let first_switch: SwitchFields = match attempt_ledger::classify_switch(
        &args.arch,
        &default_exec_ctor,
        &exec_ctor,
        None,
        explicit_constructor,
        None,
    ) {
        Ok(fields) => fields,
        Err(error) => {
            eprintln!("sealed_clean_capture: refused: {error}");
            return 2;
        }
    };
    let exec_name = if args.exec_name.is_empty() {
        format!("{}_EXEC", base.to_uppercase())
    } else {
        args.exec_name.clone()
    };

    let workdir = if !args.workdir.is_empty() {
        resolve_path(Path::new(&args.workdir))
    } else {
        root.join(".bench/sealed_clean_capture").join(&task)
    };
    if workdir.exists() && !args.keep_workdir {
        let _ = fs::remove_dir_all(&workdir);
    }
    let run_dir = workdir.join("run");
    let build_dir = workdir.join("plugin_build");
    let child_work = workdir.join("child_work");
    for d in [&run_dir, &child_work] {
        if let Err(error) = fs::create_dir_all(d) {
            eprintln!("sealed_clean_capture: {error}");
            return 1;
        }
    }
    let _ = fs::set_permissions(&child_work, fs::Permissions::from_mode(0o700));

    let answer_fed = run_dir.join("answer.fed");
    if let Err(error) = fs::copy(&answer_path, &answer_fed) {
        eprintln!("sealed_clean_capture: {error}");
        return 1;
    }
    let answer_fed_sha = sha256_file(&answer_fed).unwrap_or_default();
    let setup_stub = workdir.join("setup.stub");
    if let Err(error) = fs::write(
        &setup_stub,
        format!("define_assert_from_elf \"{object_const}\" \"{object_abs}\"\n"),
    ) {
        eprintln!("sealed_clean_capture: {error}");
        return 1;
    }

    let (mut plugin, mut plugin_sha) = match build_plugin(
        &image_dir,
        &build_dir,
        &args.arch,
        &theorem,
        &statement_abs,
        &object_abs,
        &answer_fed,
        &mc_name,
        &trim_name,
        &exec_name,
        &exec_ctor,
        &setup_stub,
        &extra_modules,
        derive_inline == 1,
        &args.cap,
        args.timeout,
    ) {
        Ok(pair) => pair,
        Err(message) => {
            eprintln!("{message}");
            return 1;
        }
    };

    let transcript = run_dir.join("verdict.transcript");
    let isolation = run_dir.join("isolation.txt");
    if args.build_only {
        let plan = J::obj([
            ("protocol", J::str("tekmerion-sealed-clean-capture-plan/v1")),
            ("task", J::str(task.clone())),
            ("arch", J::str(args.arch.clone())),
            ("theorem", J::str(theorem.clone())),
            ("image_dir", J::str(image_dir.to_string_lossy().to_string())),
            (
                "image_manifest_path",
                J::str(manifest_path.to_string_lossy().to_string()),
            ),
            (
                "image_manifest_sha256",
                J::str(sha256_file(&manifest_path).unwrap_or_default()),
            ),
            (
                "image_freeze_digest",
                image_manifest
                    .get("freeze_digest")
                    .cloned()
                    .unwrap_or(J::Null),
            ),
            ("capture_mode", J::str(args.mode.clone())),
            (
                "server_bin",
                J::str(server_bin.to_string_lossy().to_string()),
            ),
            (
                "adjudicator",
                J::str(adjudicator.to_string_lossy().to_string()),
            ),
            (
                "library_dir",
                J::str(library_dir.to_string_lossy().to_string()),
            ),
            (
                "needed",
                J::Arr(needed.iter().cloned().map(J::str).collect()),
            ),
            (
                "object_path",
                J::str(object_path.to_string_lossy().to_string()),
            ),
            ("object_abs", J::str(object_abs.clone())),
            (
                "statement_abs",
                J::str(statement_abs.to_string_lossy().to_string()),
            ),
            ("expected", J::str(expected.clone())),
            ("expected_source", J::str(expected_source.clone())),
            ("expected_object", J::str(expected_object.clone())),
            ("derive_inline", J::int(derive_inline)),
            ("manifest_statement", J::str(manifest_statement.clone())),
            (
                "answer_path",
                J::str(answer_path.to_string_lossy().to_string()),
            ),
            (
                "answer_fed",
                J::str(answer_fed.to_string_lossy().to_string()),
            ),
            ("answer_fed_sha", J::str(answer_fed_sha.clone())),
            (
                "sealed_manifest",
                J::str(sealed_manifest.to_string_lossy().to_string()),
            ),
            ("plugin", J::str(plugin.to_string_lossy().to_string())),
            ("plugin_sha", J::str(plugin_sha.clone())),
            ("workdir", J::str(workdir.to_string_lossy().to_string())),
            ("run_dir", J::str(run_dir.to_string_lossy().to_string())),
            (
                "child_work",
                J::str(child_work.to_string_lossy().to_string()),
            ),
            (
                "transcript",
                J::str(transcript.to_string_lossy().to_string()),
            ),
            ("isolation", J::str(isolation.to_string_lossy().to_string())),
            ("exec_ctor", J::str(exec_ctor.clone())),
            ("default_exec_ctor", J::str(default_exec_ctor.clone())),
            ("exec_ctor_explicit", J::Bool(explicit_constructor)),
            (
                "exec_ctor_switch_kind",
                J::str(first_switch.switch_kind.clone()),
            ),
            (
                "exec_ctor_automatic_retry",
                J::Bool(first_switch.automatic_retry),
            ),
            (
                "exec_ctor_manual_switch",
                J::Bool(first_switch.manual_switch),
            ),
            ("exec_ctor_hand_choice", J::Bool(first_switch.hand_choice)),
            (
                "attempt_ledger",
                J::str(
                    workdir
                        .join("attempt-ledger.json")
                        .to_string_lossy()
                        .to_string(),
                ),
            ),
            ("upstream", J::str(upstream.to_string_lossy().to_string())),
        ]);
        let text = format!("{}\n", plan.dumps_pretty(2, true, true));
        if !args.plan_out.is_empty() {
            let plan_path = resolve_path(Path::new(&args.plan_out));
            if let Some(parent) = plan_path.parent() {
                let _ = fs::create_dir_all(parent);
            }
            if let Err(error) = fs::write(&plan_path, text) {
                eprintln!("sealed_clean_capture: {error}");
                return 1;
            }
        } else {
            print!("{text}");
        }
        return 0;
    }

    let prohibited_tokens: Vec<String> = image_manifest
        .get("prohibited_plugin_tokens")
        .and_then(J::as_arr)
        .map(|a| a.iter().map(J::py_str).collect())
        .unwrap_or_default();
    let mut ready_wall: Option<f64> = None;
    let mut parent_pid = String::new();
    let mut cold_bin: Option<PathBuf> = None;
    let mut cold_bin_sha = String::new();
    let mut cold_pid = String::new();
    if args.mode == "cold" {
        if let Some(err) = meta_pin_check(&image_dir, &manifest_path, &args.arch) {
            eprintln!("sealed_clean_capture: refused: {err}");
            return 3;
        }
        if !args.cold_bin.is_empty() {
            let path = resolve_path(Path::new(&args.cold_bin));
            if !path.is_file() {
                eprintln!(
                    "sealed_clean_capture: refused: cold-bin missing: {}",
                    path.display()
                );
                return 3;
            }
            cold_bin_sha = sha256_file(&path).unwrap_or_default();
            cold_bin = Some(path);
        } else {
            match build_cold_leader(
                &image_dir,
                &workdir.join("cold_build"),
                &args.arch,
                &args.cap,
                args.timeout,
            ) {
                Ok((bin, sha)) => {
                    cold_bin = Some(bin);
                    cold_bin_sha = sha;
                }
                Err(message) => {
                    eprintln!("{message}");
                    return 1;
                }
            }
        }
    }

    struct ExecuteOutcome {
        response: Rec,
        total_wall: f64,
        cold_pid: String,
        parent_pid: String,
        ready_wall: Option<f64>,
    }
    let mut execute_once = |plugin_path: &Path,
                            plugin_sha_value: &str,
                            attempt_transcript: &Path,
                            attempt_isolation: &Path,
                            cold_bin: &Option<PathBuf>,
                            cold_bin_sha: &str|
     -> Result<ExecuteOutcome, String> {
        if args.mode == "cold" {
            if let Some(err) =
                plugin_policy_check(plugin_path, plugin_sha_value, &prohibited_tokens)
            {
                return Err(err);
            }
            let Some(bin) = cold_bin else {
                return Err("cold bin missing".to_string());
            };
            let start = SystemTime::now();
            let start_epoch = start
                .duration_since(UNIX_EPOCH)
                .map(|d| d.as_secs())
                .unwrap_or(0);
            let argv: Vec<String> = vec![
                tools_dir().join("cap.sh").to_string_lossy().to_string(),
                "--timeout".to_string(),
                args.timeout.to_string(),
                args.cap.clone(),
                "--".to_string(),
                bin.to_string_lossy().to_string(),
                "--image".to_string(),
                image_dir.to_string_lossy().to_string(),
                "--plugin".to_string(),
                plugin_path.to_string_lossy().to_string(),
                "--plugin-sha256".to_string(),
                plugin_sha_value.to_string(),
                "--isolation".to_string(),
                attempt_isolation.to_string_lossy().to_string(),
                "--workdir".to_string(),
                child_work.to_string_lossy().to_string(),
            ];
            let log_file = fs::File::create(attempt_transcript).map_err(|e| format!("{e}"))?;
            let log_clone = log_file.try_clone().map_err(|e| format!("{e}"))?;
            let mut cmd = Command::new(&argv[0]);
            cmd.args(&argv[1..])
                .current_dir(&root)
                .stdin(Stdio::null())
                .stdout(Stdio::from(log_file))
                .stderr(Stdio::from(log_clone));
            let mut child = cmd.spawn().map_err(|e| format!("{e}"))?;
            cold_pid = child.id().to_string();
            let status = child.wait().map_err(|e| format!("{e}"))?;
            let rc = status.code().unwrap_or(1) as i64;
            let wall = start.elapsed().map(|d| d.as_secs_f64()).unwrap_or(0.0);
            let mut response = Rec::new("RESULT");
            response.set("id", format!("obligation-cold-{start_epoch}"));
            response.set("rc", rc.to_string());
            response.set("child_pid", cold_pid.clone());
            response.set("child_wall_s", format!("{wall:.6}"));
            response.set("parent_unchanged", "n/a-cold");
            response.set("scratch_purged", "yes");
            return Ok(ExecuteOutcome {
                response,
                total_wall: wall,
                cold_pid: cold_pid.clone(),
                parent_pid: parent_pid.clone(),
                ready_wall,
            });
        }
        let socket_path;
        let server_log;
        if !args.server_socket.is_empty() {
            socket_path = resolve_path(Path::new(&args.server_socket));
            if !args.server_log.is_empty() {
                let log_path = PathBuf::from(&args.server_log);
                if let Ok(text) = fs::read_to_string(&log_path) {
                    for line in text.lines() {
                        if line.contains("SEALED_CLEAN_SERVER_READY") {
                            for token in line.split(' ') {
                                if let Some(pid) = token.strip_prefix("pid=") {
                                    parent_pid = pid.to_string();
                                }
                            }
                            break;
                        }
                    }
                }
            }
            server_log = None;
        } else {
            socket_path = run_dir.join("fork.sock");
            let log = run_dir.join("server.log");
            server_log = Some(log);
        }
        let start = Instant::now();
        let mut proc_opt: Option<ServerProc> = None;
        if args.server_socket.is_empty() {
            let log = server_log.as_ref().unwrap();
            let proc = start_server(StartServerOptions {
                image_dir: &image_dir,
                server_bin: &server_bin,
                socket_path: &socket_path,
                log_path: log,
                timeout_s: 180,
                pass_fds: Vec::new(),
                env: None,
                max_workers: None,
                memory_budget_mb: None,
                per_worker_memory_mb: None,
            })?;
            parent_pid = proc.pid.to_string();
            ready_wall = proc.ready_wall;
            proc_opt = Some(proc);
        }
        let request = vec![
            (
                "id".to_string(),
                format!(
                    "obligation-{}",
                    SystemTime::now()
                        .duration_since(UNIX_EPOCH)
                        .map(|d| d.as_secs())
                        .unwrap_or(0)
                ),
            ),
            ("arch".to_string(), args.arch.clone()),
            (
                "plugin".to_string(),
                plugin_path.to_string_lossy().to_string(),
            ),
            ("plugin_sha256".to_string(), plugin_sha_value.to_string()),
            (
                "out".to_string(),
                attempt_transcript.to_string_lossy().to_string(),
            ),
            (
                "isolation".to_string(),
                attempt_isolation.to_string_lossy().to_string(),
            ),
            (
                "workdir".to_string(),
                child_work.to_string_lossy().to_string(),
            ),
            ("cleanup".to_string(), "1".to_string()),
        ];
        let response_result = send_request(&socket_path, &request, args.timeout);
        if let Some(proc) = proc_opt.as_mut() {
            proc.terminate();
        }
        let response = response_result?;
        let wall = start.elapsed().as_secs_f64();
        Ok(ExecuteOutcome {
            response,
            total_wall: wall,
            cold_pid: cold_pid.clone(),
            parent_pid: parent_pid.clone(),
            ready_wall,
        })
    };

    let attempt_ledger_path = workdir.join("attempt-ledger.json");
    let record_kernel_attempt = |ctor: &str,
                                 switch_kind: &str,
                                 explicit_flag: bool,
                                 kernel_rc_value: i64,
                                 attempt_transcript: &Path|
     -> Result<PValue, String> {
        attempt_ledger::record_attempt(RecordArgs {
            ledger_path: &attempt_ledger_path,
            task: &task,
            arch: &args.arch,
            default_constructor: &default_exec_ctor,
            constructor: ctor,
            kernel_rc: kernel_rc_value,
            transcript_path: &attempt_transcript.to_string_lossy(),
            switch_kind: Some(switch_kind),
            explicit_constructor: explicit_flag,
            adjudicator_rc: None,
            reason: None,
            status: None,
            hand_choice: None,
            attempt_budget: None,
        })
    };
    let finalize_kernel_attempt = |outcome: &str,
                                   status: &str,
                                   reason: &str,
                                   adjudicator_rc: Option<i64>|
     -> Result<PValue, String> {
        attempt_ledger::finalize_attempt(FinalizeArgs {
            ledger_path: &attempt_ledger_path,
            attempt_index: None,
            outcome,
            status: Some(status),
            reason: Some(reason),
            adjudicator_rc,
            kernel_rc: None,
        })
    };

    let attempt1_transcript = run_dir.join("verdict.attempt1.transcript");
    let attempt1_isolation = run_dir.join("isolation.attempt1.txt");
    let mut outcome = match execute_once(
        &plugin,
        &plugin_sha,
        &attempt1_transcript,
        &attempt1_isolation,
        &cold_bin,
        &cold_bin_sha,
    ) {
        Ok(value) => value,
        Err(message) => {
            eprintln!("sealed_clean_capture: refused: {message}");
            return 3;
        }
    };
    let mut kernel_rc = if outcome.response.get("_kind") == Some("RESULT") {
        outcome
            .response
            .get("rc")
            .and_then(|v| v.parse::<i64>().ok())
            .unwrap_or(255)
    } else {
        1
    };
    if let Err(error) = record_kernel_attempt(
        &exec_ctor,
        &first_switch.switch_kind,
        explicit_constructor,
        kernel_rc,
        &attempt1_transcript,
    ) {
        eprintln!("sealed_clean_capture: REFUSED: cannot record attempt: {error}");
        return 7;
    }
    let mut retried = 0;
    let mut attempt_count = 1;
    let manual_switch_flag = if first_switch.manual_switch { 1 } else { 0 };
    let first_text = fs::read_to_string(&attempt1_transcript).unwrap_or_default();
    if let Err(message) =
        reuse_guard::refuse_text("sealed_clean_capture attempt transcript", &first_text)
    {
        eprintln!("sealed_clean_capture: REFUSED: {message}");
        return 2;
    }
    if automatic_retry_decision(&args.arch, &exec_ctor, explicit_constructor, &first_text) {
        retried = 1;
        attempt_count = 2;
        for (src_name, dst_name) in [
            ("sealed_plugin.ml", "sealed_plugin.attempt1.ml"),
            ("plugin.build.log", "plugin.attempt1.build.log"),
        ] {
            let src = build_dir.join(src_name);
            if src.is_file() {
                let _ = fs::copy(&src, run_dir.join(dst_name));
            }
        }
        println!(
            "sealed_clean_capture: RETRY: first transcript shows the bytes_loaded constructor mismatch; rebuilding with X86_MK_CORE_EXEC_RULE"
        );
        exec_ctor = "X86_MK_CORE_EXEC_RULE".to_string();
        let rebuilt = build_plugin(
            &image_dir,
            &build_dir,
            &args.arch,
            &theorem,
            &statement_abs,
            &object_abs,
            &answer_fed,
            &mc_name,
            &trim_name,
            &exec_name,
            &exec_ctor,
            &setup_stub,
            &extra_modules,
            derive_inline == 1,
            &args.cap,
            args.timeout,
        );
        let (p, s) = match rebuilt {
            Ok(pair) => pair,
            Err(message) => {
                let _ = finalize_kernel_attempt(
                    "refused",
                    "failed",
                    &format!("retry-refused-{message}"),
                    None,
                );
                eprintln!("sealed_clean_capture: refused: {message}");
                return 3;
            }
        };
        plugin = p;
        plugin_sha = s;
        let attempt2_transcript = run_dir.join("verdict.attempt2.transcript");
        let attempt2_isolation = run_dir.join("isolation.attempt2.txt");
        outcome = match execute_once(
            &plugin,
            &plugin_sha,
            &attempt2_transcript,
            &attempt2_isolation,
            &cold_bin,
            &cold_bin_sha,
        ) {
            Ok(value) => value,
            Err(message) => {
                let _ = finalize_kernel_attempt(
                    "refused",
                    "failed",
                    &format!("retry-refused-{message}"),
                    None,
                );
                eprintln!("sealed_clean_capture: refused: {message}");
                return 3;
            }
        };
        kernel_rc = if outcome.response.get("_kind") == Some("RESULT") {
            outcome
                .response
                .get("rc")
                .and_then(|v| v.parse::<i64>().ok())
                .unwrap_or(255)
        } else {
            1
        };
        if let Err(error) = record_kernel_attempt(
            "X86_MK_CORE_EXEC_RULE",
            "automatic_retry",
            false,
            kernel_rc,
            &attempt2_transcript,
        ) {
            eprintln!("sealed_clean_capture: REFUSED: cannot record retry attempt: {error}");
            return 7;
        }
        let _ = fs::copy(&attempt2_transcript, &transcript);
        if attempt2_isolation.is_file() {
            let _ = fs::copy(&attempt2_isolation, &isolation);
        }
    } else {
        let _ = fs::copy(&attempt1_transcript, &transcript);
        if attempt1_isolation.is_file() {
            let _ = fs::copy(&attempt1_isolation, &isolation);
        }
    }

    if !transcript.is_file() {
        eprintln!("sealed_clean_capture: REFUSED: final transcript missing");
        return 7;
    }
    if let Ok(final_text) = fs::read_to_string(&transcript) {
        if let Err(message) =
            reuse_guard::refuse_text("sealed_clean_capture final transcript", &final_text)
        {
            eprintln!("sealed_clean_capture: REFUSED: {message}");
            return 2;
        }
    }
    let (_, ledger_problems) =
        attempt_ledger::validate_ledger_file(&attempt_ledger_path, None, true, None, false);
    if !ledger_problems.is_empty() {
        for problem in &ledger_problems {
            eprintln!("sealed_clean_capture: attempt ledger: {problem}");
        }
        eprintln!(
            "sealed_clean_capture: REFUSED: kernel attempt ledger invalid or transcript missing"
        );
        return 7;
    }

    if derive_inline == 1 {
        match sealed_capture_binding::extract(&transcript.to_string_lossy()) {
            Ok(digest) => expected = digest,
            Err(_) => {
                let _ =
                    finalize_kernel_attempt("refused", "failed", "expected-digest-missing", None);
                eprintln!(
                    "sealed_clean_capture: REFUSED: no derivable expected digest in transcript"
                );
                return 4;
            }
        }
    }

    let mut manifest_lines: Vec<String> = vec![
        "===SEALED MANIFEST===".to_string(),
        format!("mode=sealed-clean-{}", args.mode),
        format!("task={task}"),
        format!("arch={}", args.arch),
        format!("image_dir={}", image_dir.display()),
        format!(
            "image_manifest_sha256={}",
            sha256_file(&manifest_path).unwrap_or_default()
        ),
        format!(
            "image_freeze_digest={}",
            image_manifest
                .get("freeze_digest")
                .map(J::py_str)
                .unwrap_or_default()
        ),
    ];
    if args.mode == "cold" {
        if let Some(bin) = &cold_bin {
            manifest_lines.push(format!("cold_bin={} sha256={cold_bin_sha}", bin.display()));
        }
    } else {
        manifest_lines.push(format!(
            "server_bin={} sha256={}",
            server_bin.display(),
            sha256_file(&server_bin).unwrap_or_default()
        ));
    }
    manifest_lines.extend([
        format!("exec_ctor={exec_ctor}"),
        format!("exec_ctor_default={default_exec_ctor}"),
        format!(
            "exec_ctor_explicit={}",
            if explicit_constructor {
                "true"
            } else {
                "false"
            }
        ),
        format!("exec_ctor_attempts={attempt_count}"),
        format!("exec_ctor_manual_switch={manual_switch_flag}"),
        format!("hand_choice_count={manual_switch_flag}"),
        format!("attempt_ledger={}", attempt_ledger_path.display()),
        format!("library_dir={}", library_dir.display()),
    ]);
    for name in &needed {
        let p = library_dir.join(name);
        manifest_lines.push(format!(
            "helper_library={} sha256={}",
            p.display(),
            sha256_file(&p).unwrap_or_default()
        ));
    }
    manifest_lines.extend([
        format!(
            "object={} sha256={}",
            object_path.display(),
            sha256_file(&object_path).unwrap_or_default()
        ),
        format!(
            "statement={} sha256={}",
            statement_abs.display(),
            sha256_file(&statement_abs).unwrap_or_default()
        ),
        format!("expected_statement_source={expected_source}"),
        format!("expected_statement_sha256={expected}"),
        format!("expected_object_sha256={expected_object}"),
        format!("upstream_proof={} reachable=no read=no", upstream.display()),
        format!(
            "answer={} sha256={}",
            answer_path.display(),
            sha256_file(&answer_path).unwrap_or_default()
        ),
        format!(
            "answer_fed={} sha256={answer_fed_sha}",
            answer_fed.display()
        ),
        format!("plugin={} sha256={plugin_sha}", plugin.display()),
    ]);
    if derive_inline == 1 {
        manifest_lines.push(format!(
            "sealed_manifest={} sha256={}",
            sealed_manifest.display(),
            sha256_file(&sealed_manifest).unwrap_or_default()
        ));
        manifest_lines.push(format!(
            "sealed_manifest_statement_sha256={manifest_statement}"
        ));
    }
    if args.mode == "cold" {
        manifest_lines.push(format!("cold_pid={cold_pid}"));
        manifest_lines.push(format!("cold_wall_s={:.6}", outcome.total_wall));
        manifest_lines.push(format!("cold_exit_code={kernel_rc}"));
        if isolation.is_file() {
            if let Ok(text) = fs::read_to_string(&isolation) {
                for line in text.lines() {
                    if line.starts_with("isolation_kernel_state_")
                        || line.starts_with("isolation_freeze_digest=")
                        || line.starts_with("isolation_manifest_sha256=")
                    {
                        manifest_lines.push(line.to_string());
                    }
                }
            }
        }
    } else {
        manifest_lines.push(format!("fork_parent_pid={}", outcome.parent_pid));
        manifest_lines.push(format!(
            "fork_child_pid={}",
            outcome.response.get("child_pid").unwrap_or("")
        ));
        manifest_lines.push(format!(
            "fork_child_wall_s={}",
            outcome.response.get("child_wall_s").unwrap_or("")
        ));
        manifest_lines.push(format!(
            "fork_parent_unchanged={}",
            outcome.response.get("parent_unchanged").unwrap_or("")
        ));
        manifest_lines.push(format!(
            "fork_scratch_purged={}",
            outcome.response.get("scratch_purged").unwrap_or("")
        ));
        if let Some(wall) = outcome.ready_wall {
            manifest_lines.push(format!("fork_ready_wall_s={wall:.6}"));
        } else {
            manifest_lines.push("fork_ready_wall_s=".to_string());
        }
        manifest_lines.push(format!("fork_total_wall_s={:.6}", outcome.total_wall));
    }
    manifest_lines.extend([
        format!("isolation_witness={}", isolation.display()),
        format!(
            "adjudicator={} sha256={}",
            adjudicator.display(),
            sha256_file(&adjudicator).unwrap_or_default()
        ),
        "===END MANIFEST===".to_string(),
    ]);
    let manifest_file = workdir.join("manifest.txt");
    let manifest_text = format!("{}\n", manifest_lines.join("\n"));
    let _ = fs::write(&manifest_file, &manifest_text);
    println!("{}", manifest_lines.join("\n"));
    println!("===FORK RESPONSE=== {}", outcome.response.py_repr());
    println!(
        "===EXEC CTOR=== ctor={exec_ctor} retried={retried} attempts={attempt_count} manual_switch={manual_switch_flag} hand_choice_count={manual_switch_flag}"
    );
    if let Ok(pv) = crate::tools::sealed_common::read_json_pv(&attempt_ledger_path) {
        for line in attempt_ledger::summary_lines(&pv) {
            println!("===KERNEL ATTEMPT=== {line}");
        }
    }
    if transcript.is_file() {
        if let Ok(text) = fs::read_to_string(&transcript) {
            print!("{text}");
            if !text.ends_with('\n') {
                println!();
            }
        }
    }

    let adj_cmd: Vec<String> = vec![
        adjudicator.to_string_lossy().to_string(),
        "--theorem".to_string(),
        theorem.clone(),
        "--conclusion-sha256".to_string(),
        expected.clone(),
        "--object-sha256".to_string(),
        expected_object.clone(),
        "--answer".to_string(),
        answer_fed.to_string_lossy().to_string(),
        "--answer-digest".to_string(),
        answer_fed_sha.clone(),
        "--transcript".to_string(),
        transcript.to_string_lossy().to_string(),
        "--exit-code".to_string(),
        kernel_rc.to_string(),
        "--source".to_string(),
        task.clone(),
    ];
    let adj = match Command::new(&adj_cmd[0]).args(&adj_cmd[1..]).output() {
        Ok(output) => output,
        Err(error) => {
            eprintln!("sealed_clean_capture: adjudicator failed: {error}");
            return 5;
        }
    };
    print!("{}", String::from_utf8_lossy(&adj.stdout));
    eprint!("{}", String::from_utf8_lossy(&adj.stderr));
    let adj_rc = adj.status.code().unwrap_or(1) as i64;
    if adj_rc != 0 {
        let _ = finalize_kernel_attempt(
            "refused",
            "failed",
            &format!("adjudicator-rejected-rc-{adj_rc}"),
            Some(adj_rc),
        );
        if let Ok(pv) = crate::tools::sealed_common::read_json_pv(&attempt_ledger_path) {
            for line in attempt_ledger::summary_lines(&pv) {
                println!("===KERNEL ATTEMPT=== {line}");
            }
        }
        eprintln!(
            "sealed_clean_capture: REFUSED: adjudicator rejected (rc={adj_rc}, kernel rc={kernel_rc})"
        );
        return 5;
    }
    let _ = finalize_kernel_attempt("checked", "passing", "adjudicated-checked", Some(0));
    let (_, final_problems) = attempt_ledger::validate_ledger_file(
        &attempt_ledger_path,
        None,
        true,
        Some("checked"),
        false,
    );
    if !final_problems.is_empty() {
        for problem in &final_problems {
            eprintln!("sealed_clean_capture: attempt ledger: {problem}");
        }
        eprintln!("sealed_clean_capture: REFUSED: final attempt ledger invalid");
        return 7;
    }
    if let Ok(pv) = crate::tools::sealed_common::read_json_pv(&attempt_ledger_path) {
        for line in attempt_ledger::summary_lines(&pv) {
            println!("===KERNEL ATTEMPT=== {line}");
        }
    }
    println!("sealed_clean_capture: CHECKED: kernel rc={kernel_rc}, adjudicator rc=0");
    if child_work.exists() {
        if let Ok(read) = fs::read_dir(&child_work) {
            for entry in read.flatten() {
                let path = entry.path();
                if path.is_dir() {
                    let _ = fs::remove_dir_all(&path);
                } else {
                    let _ = fs::remove_file(&path);
                }
            }
        }
        let _ = fs::remove_dir(&child_work);
    }
    0
}

use crate::tools::measurement_util::PValue;

/// Resolve a sibling native tool binary next to the running executable (or in
/// the repository's target/debug|release directories). Used by native
/// orchestrators that invoke other ported binaries without Python.
pub fn sibling_tool(name: &str) -> Result<PathBuf, String> {
    if let Ok(exe) = std::env::current_exe() {
        if let Some(parent) = exe.parent() {
            let candidate = parent.join(name);
            if candidate.is_file() {
                return Ok(candidate);
            }
        }
    }
    let root = repo_root();
    for profile in ["debug", "release"] {
        let candidate = root.join("target").join(profile).join(name);
        if candidate.is_file() {
            return Ok(candidate);
        }
    }
    Err(format!("native tool binary not found: {name}"))
}
