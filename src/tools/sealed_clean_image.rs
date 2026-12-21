//! Native port of `tools/sealed_clean_image.py` (T11.131.6g).
//!
//! Deterministic sealed-clean HOL/kernel image builder and auditor.
//! **Not on the verdict path.**

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use crate::tools::library_trust_guard;
use crate::tools::py_json::{self, ParseOptions, J};
use crate::tools::sealed_common;
use crate::tools::sha256;
use crate::tools::subprocess::{self, SubprocessOptions};

pub const PROTOCOL: &str = "tekmerion-sealed-clean-image";
pub const MANIFEST_PROTOCOL: &str = "tekmerion-sealed-clean-image-manifest";
pub const OCAML_TOOL_TIMEOUT_MS: u64 = 30_000;
pub const OCAML_OBJINFO_MAX_OUTPUT_BYTES: usize = 64 * 1024 * 1024;

pub const PROBE_SOURCE: &str = "(* generated deterministic sealed-clean probe module; do not edit *)\nlet module_init_end = Unix.gettimeofday ()\nlet () = Printf.eprintf \"SEALED_CLEAN_MODULE_INIT_END %.6f\\n%!\" module_init_end\n";

pub const RLIMIT_SOURCE: &str = "/* generated deterministic sealed-clean rlimit stub; do not edit */\n#include <sys/resource.h>\n#include <errno.h>\n#include <caml/mlvalues.h>\n#include <caml/fail.h>\n#include <caml/memory.h>\n\nCAMLprim value tekmerion_set_rlimit_as_mb(value v_mb) {\n  CAMLparam1(v_mb);\n  long mb = Long_val(v_mb);\n  if (mb <= 0) caml_invalid_argument(\"mb\");\n  struct rlimit rl;\n  if (getrlimit(RLIMIT_AS, &rl) != 0) {\n    caml_failwith(\"getrlimit(RLIMIT_AS) failed\");\n  }\n  rlim_t lim = (rlim_t)mb * (rlim_t)1024 * (rlim_t)1024;\n  if (rl.rlim_max != RLIM_INFINITY && lim > rl.rlim_max) lim = rl.rlim_max;\n  if (rl.rlim_cur != RLIM_INFINITY && rl.rlim_cur < lim) lim = rl.rlim_cur;\n  rl.rlim_cur = lim;\n  rl.rlim_max = lim;\n  if (setrlimit(RLIMIT_AS, &rl) != 0) {\n    caml_failwith(\"setrlimit(RLIMIT_AS) failed\");\n  }\n  CAMLreturn(Val_unit);\n}\n";

pub fn repo_root() -> PathBuf {
    sealed_common::root_abs()
}

pub fn default_allowlist() -> PathBuf {
    repo_root().join("research/sealed/sealed-clean/allowlist.json")
}

pub fn server_source() -> PathBuf {
    repo_root().join("tools/sealed_clean_fork_server.ml")
}

pub fn h_default() -> PathBuf {
    std::env::var("HOL_LIGHT_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|_| repo_root().join(".bench/hol-light-stamp3"))
}

pub fn g_default() -> PathBuf {
    std::env::var("APPROVED_LIB_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|_| repo_root().join(".bench/xcii34/gen"))
}

fn canonical_json(value: &J) -> String {
    value.dumps_canonical(true)
}

fn sha256_bytes(data: &[u8]) -> String {
    sha256::hex(data)
}

fn sha256_file(path: &Path) -> Result<String, String> {
    sha256::hex_file(path)
}

fn load_json_relaxed(path: &Path) -> Result<J, String> {
    let text = sealed_common::read_text(path)?;
    py_json::parse(&text, ParseOptions::relaxed()).map_err(|e| format!("{e:?}"))
}

fn j_str_array(value: Option<&J>) -> Vec<String> {
    value
        .and_then(J::as_arr)
        .map(|items| {
            items
                .iter()
                .filter_map(|item| item.as_str().map(|s| s.to_string()))
                .collect()
        })
        .unwrap_or_default()
}

fn py_bool(value: bool) -> &'static str {
    if value {
        "true"
    } else {
        "false"
    }
}

fn json_dumps_compact(value: &J) -> String {
    value.dumps_default(false)
}

pub fn load_allowlist(path: &Path) -> Result<J, String> {
    let data = load_json_relaxed(path).map_err(|_| {
        format!(
            "sealed_clean_image: bad allowlist protocol/version: {}",
            path.display()
        )
    })?;
    let protocol = data.get("protocol").and_then(J::as_str);
    let version = data.get("version").and_then(J::as_i64);
    if protocol != Some(PROTOCOL) || version != Some(1) {
        return Err(format!(
            "sealed_clean_image: bad allowlist protocol/version: {}",
            path.display()
        ));
    }
    let construction = data.get("construction");
    if construction
        .and_then(|c| c.get("development_session_deletion"))
        .and_then(J::as_bool)
        != Some(false)
    {
        return Err("sealed_clean_image: allowlist must forbid dev-session deletion".to_string());
    }
    if construction
        .and_then(|c| c.get("mont_help_loaded"))
        .and_then(J::as_bool)
        != Some(false)
    {
        return Err("sealed_clean_image: allowlist must forbid Mont_help loading".to_string());
    }
    Ok(data)
}

fn file_record(path: &Path, relpath: &str) -> Result<J, String> {
    if !path.is_file() {
        return Err(format!(
            "sealed_clean_image: missing allowlisted input {}",
            path.display()
        ));
    }
    let data = fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(J::obj([
        ("path", J::str(relpath.to_string())),
        ("bytes", J::int(data.len() as i64)),
        ("sha256", J::str(sha256_bytes(&data))),
    ]))
}

fn obj_str<'a>(value: &'a J, key: &str) -> &'a str {
    value.get(key).and_then(J::as_str).unwrap_or("")
}

/// Parse `ocamlobjinfo` stdout into the unit/import structure recorded by the
/// prototype. `file` is reported as the object's basename.
pub fn parse_ocamlobjinfo(text: &str, file_name: &str) -> J {
    let mut modules: Vec<J> = Vec::new();
    let mut current: Option<Vec<(String, J)>> = None;
    let mut section: Option<String> = None;
    let flush = |current: &mut Option<Vec<(String, J)>>, modules: &mut Vec<J>| {
        if let Some(fields) = current.take() {
            let name = fields
                .iter()
                .find(|(k, _)| k == "name")
                .and_then(|(_, v)| v.as_str())
                .unwrap_or("");
            if !name.is_empty() {
                modules.push(J::Obj(fields));
            }
        }
    };
    for raw in text.lines() {
        let line = raw.trim_end_matches('\n');
        if line.is_empty() {
            continue;
        }
        if line.starts_with("File ") {
            continue;
        }
        if let Some(rest) = line.strip_prefix("Name: ") {
            flush(&mut current, &mut modules);
            current = Some(vec![
                ("name".to_string(), J::str(rest.trim().to_string())),
                ("crc".to_string(), J::Null),
                ("globals_defined".to_string(), J::Arr(Vec::new())),
                ("interfaces_imported".to_string(), J::Arr(Vec::new())),
                ("implementations_imported".to_string(), J::Arr(Vec::new())),
            ]);
            section = None;
            continue;
        }
        let Some(fields) = current.as_mut() else {
            continue;
        };
        if let Some(rest) = line.strip_prefix("CRC of implementation: ") {
            if let Some((_, v)) = fields.iter_mut().find(|(k, _)| k == "crc") {
                *v = J::str(rest.trim().to_string());
            }
            continue;
        }
        if line.starts_with("Globals defined:") {
            section = Some("globals".to_string());
            continue;
        }
        if line.starts_with("Interfaces imported:") {
            section = Some("interfaces".to_string());
            continue;
        }
        if line.starts_with("Implementations imported:") {
            section = Some("implementations".to_string());
            continue;
        }
        if line.starts_with("Clambda approximation:") {
            section = None;
            continue;
        }
        let _ = fields;
        if let Some(sec) = section.as_deref() {
            let parts: Vec<&str> = line.split_whitespace().collect();
            if sec == "globals" {
                if let Some(first) = parts.first() {
                    let key = "globals_defined";
                    if let Some((_, J::Arr(items))) =
                        current.as_mut().unwrap().iter_mut().find(|(k, _)| k == key)
                    {
                        items.push(J::str((*first).to_string()));
                    }
                }
            } else if parts.len() >= 2
                && parts[0].len() == 32
                && parts[0].bytes().all(|b| b.is_ascii_hexdigit())
            {
                let key = format!("{sec}_imported");
                if let Some((_, J::Arr(items))) = current
                    .as_mut()
                    .unwrap()
                    .iter_mut()
                    .find(|(k, _)| k == &key)
                {
                    items.push(J::obj([
                        ("crc", J::str(parts[0].to_string())),
                        ("module", J::str(parts[1].to_string())),
                    ]));
                }
            }
        }
    }
    flush(&mut current, &mut modules);
    J::obj([
        ("file", J::str(file_name.to_string())),
        ("units", J::Arr(modules)),
    ])
}

pub fn ocamlobjinfo(h_dir: &Path, obj: &Path) -> Result<J, String> {
    ocamlobjinfo_with_timeout(h_dir, obj, OCAML_TOOL_TIMEOUT_MS)
}

/// Run `ocamlobjinfo` under a bounded timeout and process-group cleanup.
/// Non-zero exits, timeouts and truncated output are reported as errors rather
/// than parsed as an incomplete module description.
pub fn ocamlobjinfo_with_timeout(h_dir: &Path, obj: &Path, timeout_ms: u64) -> Result<J, String> {
    let mut tool = h_dir.join("_opam/bin/ocamlobjinfo");
    if !tool.is_file() {
        tool = h_dir.join("_opam/bin/ocamlobjinfo.opt");
    }
    let argv = vec![
        tool.to_string_lossy().into_owned(),
        obj.to_string_lossy().into_owned(),
    ];
    let options = SubprocessOptions {
        timeout_ms: Some(timeout_ms),
        max_output_bytes: OCAML_OBJINFO_MAX_OUTPUT_BYTES,
        ..SubprocessOptions::default()
    };
    let output = subprocess::run(&argv, &options).map_err(|error| {
        format!(
            "sealed_clean_image: ocamlobjinfo failed for {}: {}",
            obj.display(),
            error.message
        )
    })?;
    if output.timed_out {
        return Err(format!(
            "sealed_clean_image: ocamlobjinfo timed out after {timeout_ms}ms for {}",
            obj.display()
        ));
    }
    if output.stdout_truncated || output.stderr_truncated {
        return Err(format!(
            "sealed_clean_image: ocamlobjinfo output exceeded {} bytes for {}",
            OCAML_OBJINFO_MAX_OUTPUT_BYTES,
            obj.display()
        ));
    }
    if !output.success {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(format!(
            "sealed_clean_image: ocamlobjinfo failed for {}: {stderr}",
            obj.display()
        ));
    }
    let name = obj.file_name().and_then(|n| n.to_str()).unwrap_or("");
    Ok(parse_ocamlobjinfo(
        &String::from_utf8_lossy(&output.stdout),
        name,
    ))
}

pub fn allowed_external_modules(allowlist: &J) -> BTreeSet<String> {
    let mut allowed: BTreeSet<String> = j_str_array(allowlist.get("runtime_external_modules"))
        .into_iter()
        .collect();
    if let Some(J::Obj(archs)) = allowlist.get("architectures") {
        for (_, cfg) in archs {
            allowed.extend(j_str_array(cfg.get("modules")));
        }
    }
    allowed.extend(j_str_array(
        allowlist.get("kernel").and_then(|k| k.get("modules")),
    ));
    allowed
}

/// `closure` is a map of unit file path to parsed `ocamlobjinfo` document.
pub fn check_closure(allowlist: &J, closure: &BTreeMap<String, J>) -> Vec<String> {
    let allowed = allowed_external_modules(allowlist);
    let mut problems = Vec::new();
    for (unit_file, info) in closure {
        let Some(units) = info.get("units").and_then(J::as_arr) else {
            continue;
        };
        for unit in units {
            let name = obj_str(unit, "name");
            for bucket in ["interfaces_imported", "implementations_imported"] {
                if let Some(items) = unit.get(bucket).and_then(J::as_arr) {
                    for item in items {
                        let module = obj_str(item, "module");
                        if module.starts_with("Stdlib") || module.starts_with("Camlinternal") {
                            continue;
                        }
                        if !allowed.contains(module) {
                            problems.push(format!("{unit_file}:{name} imports {module}"));
                        }
                    }
                }
            }
        }
    }
    problems
}

pub fn allowed_tokens_check(allowlist: &J, files: &BTreeMap<String, Vec<u8>>) -> Vec<String> {
    let mut problems = Vec::new();
    let forbidden_names: BTreeSet<String> = j_str_array(allowlist.get("prohibited_file_names"))
        .into_iter()
        .collect();
    let tokens: Vec<String> = j_str_array(allowlist.get("prohibited_environment_tokens"));
    for (relpath, data) in files {
        let base = Path::new(relpath)
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("");
        if forbidden_names.contains(base) || base.starts_with("TEKMERION_PRELOADED_IMAGE_MARKER") {
            problems.push(format!("prohibited-file-name:{relpath}"));
        }
        if relpath.starts_with("lib/") && relpath.ends_with(".ml") {
            for token in &tokens {
                if data
                    .windows(token.as_bytes().len())
                    .any(|w| w == token.as_bytes())
                {
                    problems.push(format!("prohibited-token:{token}:{relpath}"));
                }
            }
        }
    }
    problems
}

fn bool_is_false(value: Option<&J>) -> bool {
    matches!(value, Some(J::Bool(false)))
}

pub fn build_image(
    arch: &str,
    out: &Path,
    meta_out: &Path,
    allowlist_path: &Path,
    hol_light_dir: Option<&Path>,
    approved_lib_dir: Option<&Path>,
    stdout: &mut dyn std::io::Write,
) -> Result<i32, String> {
    let root = repo_root();
    let allowlist_path = resolve_path(allowlist_path);
    let allowlist = load_allowlist(&allowlist_path)?;
    let Some(arch_cfg) = allowlist
        .get("architectures")
        .and_then(|a| a.get(arch))
        .cloned()
    else {
        return Err(format!("sealed_clean_image: unknown arch {arch}"));
    };
    let out = resolve_path(out);
    let meta_out = resolve_path(meta_out);
    if out.exists() {
        let nonempty = fs::read_dir(&out)
            .map(|mut it| it.next().is_some())
            .unwrap_or(false);
        if nonempty {
            return Err(format!(
                "sealed_clean_image: output directory not empty: {}",
                out.display()
            ));
        }
        let _ = fs::remove_dir(&out);
    }
    let image = out.join("image");
    let lib = image.join("lib");
    let src = image.join("src");
    fs::create_dir_all(&lib).map_err(|e| format!("{}: {e}", lib.display()))?;
    fs::create_dir_all(&src).map_err(|e| format!("{}: {e}", src.display()))?;
    if let Some(parent) = meta_out.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("{}: {e}", parent.display()))?;
    }

    let h_dir = hol_light_dir.map(resolve_path).unwrap_or_else(h_default);
    let g_dir = approved_lib_dir.map(resolve_path).unwrap_or_else(g_default);

    let mut modules = j_str_array(allowlist.get("kernel").and_then(|k| k.get("modules")));
    modules.extend(j_str_array(arch_cfg.get("modules")));

    let mut external_inputs: Vec<J> = Vec::new();
    let mut image_files: Vec<J> = Vec::new();
    let mut file_bytes: BTreeMap<String, Vec<u8>> = BTreeMap::new();

    let mut kernel_files = j_str_array(allowlist.get("kernel").and_then(|k| k.get("files")));
    kernel_files.sort();
    for rel in kernel_files {
        let path = root.join(&rel);
        external_inputs.push(file_record(&path, &rel)?);
    }

    let mut library_files = j_str_array(arch_cfg.get("library_files"));
    library_files.sort();
    for rel in library_files {
        let src_path = if rel.starts_with(".bench/xcii34/gen/") {
            g_dir.join(Path::new(&rel).file_name().unwrap())
        } else if rel.starts_with(".bench/hol-light-stamp3/") {
            h_dir.join(Path::new(&rel).file_name().unwrap())
        } else {
            root.join(&rel)
        };
        let data = fs::read(&src_path).map_err(|e| format!("{}: {e}", src_path.display()))?;
        let name = Path::new(&rel).file_name().unwrap().to_string_lossy();
        let dest_rel = format!("lib/{name}");
        let dest = image.join(&dest_rel);
        fs::write(&dest, &data).map_err(|e| format!("{}: {e}", dest.display()))?;
        file_bytes.insert(dest_rel.clone(), data.clone());
        image_files.push(J::obj([
            ("path", J::str(dest_rel)),
            ("bytes", J::int(data.len() as i64)),
            ("sha256", J::str(sha256_bytes(&data))),
        ]));
        external_inputs.push(file_record(&src_path, &rel)?);
    }

    let allowlist_bytes =
        fs::read(&allowlist_path).map_err(|e| format!("{}: {e}", allowlist_path.display()))?;
    fs::write(image.join("allowlist.json"), &allowlist_bytes)
        .map_err(|e| format!("{}: {e}", image.join("allowlist.json").display()))?;
    file_bytes.insert("allowlist.json".to_string(), allowlist_bytes.clone());
    image_files.push(J::obj([
        ("path", J::str("allowlist.json")),
        ("bytes", J::int(allowlist_bytes.len() as i64)),
        ("sha256", J::str(sha256_bytes(&allowlist_bytes))),
    ]));

    let server_path = server_source();
    let server_bytes =
        fs::read(&server_path).map_err(|e| format!("{}: {e}", server_path.display()))?;
    fs::write(src.join("sealed_clean_server.ml"), &server_bytes)
        .map_err(|e| format!("{}: {e}", server_path.display()))?;
    file_bytes.insert(
        "src/sealed_clean_server.ml".to_string(),
        server_bytes.clone(),
    );
    image_files.push(J::obj([
        ("path", J::str("src/sealed_clean_server.ml")),
        ("bytes", J::int(server_bytes.len() as i64)),
        ("sha256", J::str(sha256_bytes(&server_bytes))),
    ]));

    let probe_bytes = PROBE_SOURCE.as_bytes().to_vec();
    fs::write(src.join("sealed_clean_probe.ml"), &probe_bytes)
        .map_err(|e| format!("{}: {e}", src.join("sealed_clean_probe.ml").display()))?;
    file_bytes.insert("src/sealed_clean_probe.ml".to_string(), probe_bytes.clone());
    image_files.push(J::obj([
        ("path", J::str("src/sealed_clean_probe.ml")),
        ("bytes", J::int(probe_bytes.len() as i64)),
        ("sha256", J::str(sha256_bytes(&probe_bytes))),
    ]));

    let rlimit_bytes = RLIMIT_SOURCE.as_bytes().to_vec();
    fs::write(src.join("sealed_clean_rlimit.c"), &rlimit_bytes)
        .map_err(|e| format!("{}: {e}", src.join("sealed_clean_rlimit.c").display()))?;
    file_bytes.insert(
        "src/sealed_clean_rlimit.c".to_string(),
        rlimit_bytes.clone(),
    );
    image_files.push(J::obj([
        ("path", J::str("src/sealed_clean_rlimit.c")),
        ("bytes", J::int(rlimit_bytes.len() as i64)),
        ("sha256", J::str(sha256_bytes(&rlimit_bytes))),
    ]));

    image_files.sort_by(|a, b| obj_str(a, "path").cmp(obj_str(b, "path")));

    let policy_problems = allowed_tokens_check(&allowlist, &file_bytes);
    if !policy_problems.is_empty() {
        return Err(format!(
            "sealed_clean_image: allowlist policy violation: {}",
            policy_problems.join(", ")
        ));
    }

    let mut closure: BTreeMap<String, J> = BTreeMap::new();
    for rec in &external_inputs {
        let rel = obj_str(rec, "path").to_string();
        let path = root.join(&rel);
        if matches!(
            path.extension().and_then(|e| e.to_str()),
            Some("cmx") | Some("cmxa")
        ) {
            closure.insert(rel, ocamlobjinfo(&h_dir, &path)?);
        }
    }
    let closure_problems = check_closure(&allowlist, &closure);
    if !closure_problems.is_empty() {
        let mut sorted = closure_problems;
        sorted.sort();
        return Err(format!(
            "sealed_clean_image: dependency closure violation: {}",
            sorted.join(", ")
        ));
    }

    let tool = h_dir.join("_opam/bin/ocamlc");
    let mut ocaml_version = J::Null;
    if tool.is_file() {
        let argv = vec![tool.to_string_lossy().into_owned(), "-version".to_string()];
        let options = SubprocessOptions {
            timeout_ms: Some(OCAML_TOOL_TIMEOUT_MS),
            max_output_bytes: 1024 * 1024,
            ..SubprocessOptions::default()
        };
        if let Ok(output) = subprocess::run(&argv, &options) {
            if output.success && !output.stdout_truncated {
                ocaml_version = J::str(String::from_utf8_lossy(&output.stdout).trim().to_string());
            }
        }
    }

    let mut sorted_inputs: Vec<J> = external_inputs.clone();
    sorted_inputs.sort_by(|a, b| obj_str(a, "path").cmp(obj_str(b, "path")));

    let mut closure_units: Vec<(String, J)> = Vec::new();
    for (key, info) in &closure {
        let units = info
            .get("units")
            .and_then(J::as_arr)
            .map(|u| u.len())
            .unwrap_or(0);
        closure_units.push((key.clone(), J::int(units as i64)));
    }
    // Move the closure values into the manifest instead of deep-cloning every
    // parsed `ocamlobjinfo` document.
    let closure_doc: Vec<(String, J)> = closure.into_iter().collect();

    let mut manifest = J::obj([
        ("protocol", J::str(MANIFEST_PROTOCOL)),
        ("version", J::int(1)),
        ("arch", J::str(arch.to_string())),
        (
            "allowlist_relative_path",
            J::str("research/sealed/sealed-clean/allowlist.json"),
        ),
        ("allowlist_sha256", J::str(sha256_bytes(&allowlist_bytes))),
        (
            "modules",
            J::Arr(modules.iter().map(|m| J::str(m.clone())).collect()),
        ),
        (
            "runtime_external_modules",
            J::Arr({
                let mut list = j_str_array(allowlist.get("runtime_external_modules"));
                list.sort();
                list.into_iter().map(J::str).collect()
            }),
        ),
        ("external_inputs", J::Arr(sorted_inputs)),
        ("image_files", J::Arr(image_files.clone())),
        ("dependency_closure", J::obj(closure_doc)),
        (
            "prohibited_module_names",
            allowlist
                .get("prohibited_module_names")
                .cloned()
                .unwrap_or(J::Arr(Vec::new())),
        ),
        (
            "prohibited_file_names",
            allowlist
                .get("prohibited_file_names")
                .cloned()
                .unwrap_or(J::Arr(Vec::new())),
        ),
        (
            "prohibited_environment_tokens",
            allowlist
                .get("prohibited_environment_tokens")
                .cloned()
                .unwrap_or(J::Arr(Vec::new())),
        ),
        (
            "prohibited_plugin_tokens",
            allowlist
                .get("prohibited_plugin_tokens")
                .cloned()
                .unwrap_or(J::Arr(Vec::new())),
        ),
        (
            "construction",
            allowlist
                .get("construction")
                .cloned()
                .unwrap_or(J::obj(Vec::<(String, J)>::new())),
        ),
        ("toolchain", J::obj([("ocamlc", ocaml_version)])),
    ]);
    let freeze_digest = sha256_bytes(canonical_json(&manifest).as_bytes());
    manifest.insert("freeze_digest", J::str(freeze_digest.clone()));
    let manifest_bytes = format!("{}\n", manifest.dumps_pretty(2, true, true)).into_bytes();
    let manifest_path = image.join("manifest.json");
    fs::write(&manifest_path, &manifest_bytes)
        .map_err(|e| format!("{}: {e}", manifest_path.display()))?;
    let manifest_sha = sha256_bytes(&manifest_bytes);
    let mut image_files_with_manifest = image_files;
    image_files_with_manifest.push(J::obj([
        ("path", J::str("manifest.json")),
        ("bytes", J::int(manifest_bytes.len() as i64)),
        ("sha256", J::str(manifest_sha.clone())),
    ]));
    image_files_with_manifest.sort_by(|a, b| obj_str(a, "path").cmp(obj_str(b, "path")));

    let mut meta_lines = vec![
        "(* generated by tools/sealed_clean_image.py; do not edit *)".to_string(),
        format!("let arch = \"{arch}\""),
        format!("let expected_manifest_sha256 = \"{manifest_sha}\""),
        format!("let freeze_digest = \"{freeze_digest}\""),
        "let allowed_files : (string * string) list = [".to_string(),
    ];
    for rec in &image_files_with_manifest {
        meta_lines.push(format!(
            "  (\"{}\", \"{}\");",
            obj_str(rec, "path"),
            obj_str(rec, "sha256")
        ));
    }
    meta_lines.push("]".to_string());
    meta_lines.push("let allowed_modules = [".to_string());
    for name in &modules {
        meta_lines.push(format!("  \"{name}\";"));
    }
    meta_lines.push("]".to_string());
    meta_lines.push("let prohibited_module_names = [".to_string());
    for name in j_str_array(allowlist.get("prohibited_module_names")) {
        meta_lines.push(format!("  \"{name}\";"));
    }
    meta_lines.push("]".to_string());
    meta_lines.push("let prohibited_file_names = [".to_string());
    for name in j_str_array(allowlist.get("prohibited_file_names")) {
        meta_lines.push(format!("  \"{name}\";"));
    }
    meta_lines.push("]".to_string());
    meta_lines.push("let prohibited_image_tokens = [".to_string());
    for token in j_str_array(allowlist.get("prohibited_environment_tokens")) {
        meta_lines.push(format!("  \"{token}\";"));
    }
    meta_lines.push("]".to_string());
    meta_lines.push("let prohibited_plugin_tokens = [".to_string());
    for token in j_str_array(allowlist.get("prohibited_plugin_tokens")) {
        meta_lines.push(format!("  \"{token}\";"));
    }
    meta_lines.push("]".to_string());
    meta_lines.push("let sentinel = ref 0".to_string());
    meta_lines.push(String::new());
    fs::write(&meta_out, meta_lines.join("\n"))
        .map_err(|e| format!("{}: {e}", meta_out.display()))?;

    let summary = J::obj([
        ("arch", J::str(arch.to_string())),
        ("image", J::str(image.to_string_lossy().to_string())),
        ("meta", J::str(meta_out.to_string_lossy().to_string())),
        ("freeze_digest", J::str(freeze_digest)),
        ("manifest_sha256", J::str(manifest_sha)),
        ("manifest_bytes", J::int(manifest_bytes.len() as i64)),
        (
            "image_files",
            J::int(image_files_with_manifest.len() as i64),
        ),
        ("external_inputs", J::int(external_inputs.len() as i64)),
        ("modules", J::Arr(modules.into_iter().map(J::str).collect())),
        ("closure_units", J::obj(closure_units)),
    ]);
    let _ = stdout;
    println!("SEALED_CLEAN_IMAGE_BUILT {}", canonical_json(&summary));
    Ok(0)
}

fn resolve_path(path: &Path) -> PathBuf {
    // Python `Path.resolve()`: absolute canonical when possible, lexical
    // absolute otherwise.
    let abs = if path.is_absolute() {
        path.to_path_buf()
    } else {
        std::env::current_dir()
            .map(|cwd| cwd.join(path))
            .unwrap_or_else(|_| path.to_path_buf())
    };
    fs::canonicalize(&abs).unwrap_or_else(|_| crate::tools::gov_util::normpath(&abs))
}

fn walk_files(dir: &Path, base: &Path, out: &mut BTreeSet<String>) {
    let Ok(read) = fs::read_dir(dir) else {
        return;
    };
    for entry in read.flatten() {
        let path = entry.path();
        let Ok(kind) = entry.file_type() else {
            continue;
        };
        if kind.is_dir() {
            walk_files(&path, base, out);
        } else if kind.is_file() {
            if let Ok(rel) = path.strip_prefix(base) {
                out.insert(rel.to_string_lossy().replace('\\', "/"));
            }
        }
    }
}

pub fn audit_image(image: &Path, meta: Option<&Path>, stdout: &mut dyn std::io::Write) -> i32 {
    let image = resolve_path(image);
    let manifest_path = image.join("manifest.json");
    let allowlist_path = image.join("allowlist.json");
    let mut fail = |reason: &str| -> i32 {
        eprintln!("sealed_clean_image: audit FAIL reason={reason}");
        eprintln!("SEALED_CLEAN_IMAGE_AUDIT_FAIL");
        1
    };
    if !manifest_path.is_file() {
        return fail("manifest-missing");
    }
    let manifest_text = match fs::read_to_string(&manifest_path) {
        Ok(text) => text,
        Err(error) => return fail(&format!("manifest-unreadable:{error}")),
    };
    let manifest = match py_json::parse(&manifest_text, ParseOptions::relaxed()) {
        Ok(value) => value,
        Err(error) => return fail(&format!("manifest-unreadable:{error:?}")),
    };
    if manifest.get("protocol").and_then(J::as_str) != Some(MANIFEST_PROTOCOL) {
        return fail("manifest-protocol");
    }
    let freeze = manifest
        .get("freeze_digest")
        .and_then(J::as_str)
        .map(|s| s.to_string());
    let body = {
        let mut members: Vec<(String, J)> = match &manifest {
            J::Obj(members) => members
                .iter()
                .filter(|(k, _)| k != "freeze_digest")
                .cloned()
                .collect(),
            _ => Vec::new(),
        };
        members.sort_by(|a, b| a.0.cmp(&b.0));
        let _ = &mut members;
        J::Obj(members)
    };
    let Some(freeze) = freeze else {
        return fail("freeze-digest-mismatch");
    };
    if freeze != sha256_bytes(canonical_json(&body).as_bytes()) {
        return fail("freeze-digest-mismatch");
    }
    if !allowlist_path.is_file() {
        return fail("allowlist-missing");
    }
    let allowlist_sha = sha256_file(&allowlist_path).unwrap_or_default();
    if manifest.get("allowlist_sha256").and_then(J::as_str) != Some(allowlist_sha.as_str()) {
        return fail("allowlist-sha256-mismatch");
    }
    let allowlist = match load_allowlist(&allowlist_path) {
        Ok(value) => value,
        Err(message) => {
            eprintln!("{message}");
            return fail("allowlist-bad");
        }
    };

    let mut listed: BTreeMap<String, J> = BTreeMap::new();
    if let Some(items) = manifest.get("image_files").and_then(J::as_arr) {
        for rec in items {
            listed.insert(obj_str(rec, "path").to_string(), rec.clone());
        }
    }
    let mut actual: BTreeSet<String> = BTreeSet::new();
    walk_files(&image, &image, &mut actual);
    actual.remove("manifest.json");
    let listed_set: BTreeSet<String> = listed.keys().cloned().collect();
    if actual != listed_set {
        let extra: Vec<String> = actual.difference(&listed_set).cloned().collect();
        let missing: Vec<String> = listed_set.difference(&actual).cloned().collect();
        return fail(&format!(
            "image-file-set-mismatch extra={} missing={}",
            py_list_strings(&extra),
            py_list_strings(&missing)
        ));
    }
    let mut file_bytes: BTreeMap<String, Vec<u8>> = BTreeMap::new();
    for (rel, rec) in &listed {
        let data = match fs::read(image.join(rel)) {
            Ok(data) => data,
            Err(error) => return fail(&format!("image-file-digest-mismatch:{rel}:{error}")),
        };
        let bytes_ok = rec.get("bytes").and_then(J::as_i64) == Some(data.len() as i64);
        let sha_ok = rec.get("sha256").and_then(J::as_str) == Some(sha256_bytes(&data).as_str());
        if !bytes_ok || !sha_ok {
            return fail(&format!("image-file-digest-mismatch:{rel}"));
        }
        file_bytes.insert(rel.clone(), data);
    }
    let policy_problems = allowed_tokens_check(&allowlist, &file_bytes);
    if !policy_problems.is_empty() {
        return fail(&format!("policy:{}", policy_problems.join(",")));
    }

    let root = repo_root();
    if let Some(external) = manifest.get("external_inputs").and_then(J::as_arr) {
        for rec in external {
            let rel = obj_str(rec, "path");
            let path = root.join(rel);
            if !path.is_file() {
                return fail(&format!("external-input-missing:{rel}"));
            }
            let sha = sha256_file(&path).unwrap_or_default();
            let size = fs::metadata(&path).map(|m| m.len() as i64).unwrap_or(-1);
            if Some(sha.as_str()) != rec.get("sha256").and_then(J::as_str)
                || rec.get("bytes").and_then(J::as_i64) != Some(size)
            {
                return fail(&format!("external-input-drift:{rel}"));
            }
        }
    }

    let findings = library_trust_guard::detect_preloaded(&image.join("lib"), &[]);
    if !findings.is_empty() {
        return fail(&format!(
            "preloaded-trust-guard-findings:{}",
            findings.join(",")
        ));
    }

    if let Some(meta_path) = meta {
        let meta_path = resolve_path(meta_path);
        if !meta_path.is_file() {
            return fail("meta-missing");
        }
        let meta_text = match fs::read_to_string(&meta_path) {
            Ok(text) => text,
            Err(_) => return fail("meta-missing"),
        };
        let want_manifest = sha256_file(&manifest_path).unwrap_or_default();
        if !meta_text.contains(&format!("expected_manifest_sha256 = \"{want_manifest}\"")) {
            return fail("meta-manifest-sha256-mismatch");
        }
        if !meta_text.contains(&format!("freeze_digest = \"{freeze}\"")) {
            return fail("meta-freeze-digest-mismatch");
        }
    }

    let manifest_sha = sha256_file(&manifest_path).unwrap_or_default();
    let external_count = manifest
        .get("external_inputs")
        .and_then(J::as_arr)
        .map(|a| a.len())
        .unwrap_or(0);
    writeln!(
        stdout,
        "sealed_clean_image: audit OK arch={} freeze_digest={} manifest_sha256={} files={} external={} preloaded_guard=allow",
        manifest.get("arch").map(J::py_str).unwrap_or_else(|| "None".to_string()),
        freeze,
        manifest_sha,
        listed.len(),
        external_count
    )
    .ok();
    writeln!(stdout, "SEALED_CLEAN_IMAGE_AUDIT_OK").ok();
    0
}

fn py_list_strings(items: &[String]) -> String {
    format!(
        "[{}]",
        items
            .iter()
            .map(|s| crate::tools::gov_util::py_repr(s))
            .collect::<Vec<_>>()
            .join(", ")
    )
}

pub fn run_cli(argv: &[String]) -> i32 {
    if argv.is_empty() || argv[0] == "-h" || argv[0] == "--help" {
        eprintln!("usage: sealed_clean_image {{build,audit}} ...");
        return if argv.is_empty() { 2 } else { 0 };
    }
    let mode = argv[0].as_str();
    let mut i = 1usize;
    let mut arch = String::new();
    let mut out = String::new();
    let mut meta_out = String::new();
    let mut allowlist = default_allowlist();
    let mut hol_dir: Option<PathBuf> = None;
    let mut approved_dir: Option<PathBuf> = None;
    let mut image = String::new();
    let mut meta: Option<PathBuf> = None;
    while i < argv.len() {
        let key = argv[i].as_str();
        let take = |i: &mut usize| -> Option<String> {
            if *i + 1 >= argv.len() {
                return None;
            }
            let value = argv[*i + 1].clone();
            *i += 2;
            Some(value)
        };
        match (mode, key) {
            (_, "-h") | (_, "--help") => return 0,
            ("build", "--arch") => match take(&mut i) {
                Some(v) => arch = v,
                None => {
                    eprintln!("sealed_clean_image: argument --arch: expected one argument");
                    return 2;
                }
            },
            ("build", "--out") => match take(&mut i) {
                Some(v) => out = v,
                None => return 2,
            },
            ("build", "--meta-out") => match take(&mut i) {
                Some(v) => meta_out = v,
                None => return 2,
            },
            ("build", "--allowlist") => match take(&mut i) {
                Some(v) => allowlist = PathBuf::from(v),
                None => return 2,
            },
            ("build", "--hol-light-dir") => match take(&mut i) {
                Some(v) => {
                    hol_dir = if v.is_empty() {
                        None
                    } else {
                        Some(PathBuf::from(v))
                    }
                }
                None => return 2,
            },
            ("build", "--approved-lib-dir") => match take(&mut i) {
                Some(v) => {
                    approved_dir = if v.is_empty() {
                        None
                    } else {
                        Some(PathBuf::from(v))
                    }
                }
                None => return 2,
            },
            ("audit", "--image") => match take(&mut i) {
                Some(v) => image = v,
                None => return 2,
            },
            ("audit", "--meta") => match take(&mut i) {
                Some(v) => {
                    meta = if v.is_empty() {
                        None
                    } else {
                        Some(PathBuf::from(v))
                    }
                }
                None => return 2,
            },
            _ => {
                eprintln!("sealed_clean_image: error: unrecognized arguments: {key}");
                return 2;
            }
        }
    }
    match mode {
        "build" => {
            if arch != "arm" && arch != "x86" {
                eprintln!("sealed_clean_image: error: argument --arch: invalid choice: '{arch}' (choose from 'arm', 'x86')");
                return 2;
            }
            if arch.is_empty() || out.is_empty() || meta_out.is_empty() {
                eprintln!("sealed_clean_image: error: --arch, --out and --meta-out are required");
                return 2;
            }
            let mut stdout = std::io::stdout();
            match build_image(
                &arch,
                Path::new(&out),
                Path::new(&meta_out),
                &allowlist,
                hol_dir.as_deref(),
                approved_dir.as_deref(),
                &mut stdout,
            ) {
                Ok(code) => code,
                Err(message) => {
                    eprintln!("{message}");
                    1
                }
            }
        }
        "audit" => {
            if image.is_empty() {
                eprintln!("sealed_clean_image: error: --image is required");
                return 2;
            }
            let mut stdout = std::io::stdout();
            audit_image(Path::new(&image), meta.as_deref(), &mut stdout)
        }
        other => {
            eprintln!("sealed_clean_image: error: invalid choice: '{other}'");
            2
        }
    }
}

// Keep explicit helpers available to tests/parity checks for the reference
// summary format.
pub fn canonical_summary(value: &J) -> String {
    json_dumps_compact(value)
}

#[allow(dead_code)]
fn _unused_bool_is_false(value: Option<&J>) -> bool {
    bool_is_false(value)
}

#[allow(dead_code)]
fn _unused_py_bool(value: bool) -> &'static str {
    py_bool(value)
}
