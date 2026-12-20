//! Native Rust port of `dev/e2e_demo/demo.py` (T11.131.7e).
//!
//! The demonstration copies the accepted x86 `bignum_madd` evidence bundle
//! into a workspace, checks it, flips one real `.text` byte in the copied
//! object, observes the real admission/bundle refusals, records a typed
//! failure event through the native failure store, restores the original bytes
//! and re-verifies. It invokes the native `evidence_dimensions` binary instead
//! of `tools/evidence_dimensions.py`; no Python runtime is involved. No proof
//! or kernel build runs unless the optional `--with-kernel` path is requested.

use std::fs;
use std::io::Read;
use std::path::{Component, Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::tools::dev_native_child::{repo_root, run_native_bin};
use crate::tools::failure_store::{self, FailureStore};
use crate::tools::json::{self, Json};
use crate::tools::sha256;

const TASK: &str = "x86.bignum_madd.BIGNUM_MADD_CORRECT";
const DEMO_RECORDED_AT: &str = "2026-12-11";
const WS_TOKEN: &str = "<workspace>";
const KERNEL_CAP: &str = "3G";
const KERNEL_TIMEOUT_DEFAULT: i64 = 2400;
const OBS_REL: &str =
    "research/axis-a/observations/x86__bignum_madd__BIGNUM_MADD_CORRECT/observation.json";
const BUNDLE_REL: &str = "research/evidence/x86.bignum_madd";
const BOUNDARY: &str = "Demonstrates invalidation and restoration of the existing accepted x86 bignum_madd artifact on a copied bundle. It does not construct a new proof, produce a new kernel verdict, or change any coverage. The pass is the existing accepted artifact; the failure is a deliberately corrupted copy; restoration re-copies the original bytes.";

// ---------------------------------------------------------------------------
// Small JSON constructors/accessors
// ---------------------------------------------------------------------------

fn js(text: impl Into<String>) -> Json {
    Json::Str(text.into())
}

fn ji(value: i64) -> Json {
    Json::Int(value)
}

fn jb(value: bool) -> Json {
    Json::Bool(value)
}

fn jo(pairs: Vec<(&str, Json)>) -> Json {
    Json::object(pairs)
}

fn jarr(items: Vec<Json>) -> Json {
    Json::array(items)
}

fn field<'a>(value: &'a Json, key: &str) -> &'a Json {
    value.get(key).unwrap_or(&Json::Null)
}

fn text_of(value: &Json) -> String {
    value.as_str().unwrap_or("").to_string()
}

fn py_bool(value: bool) -> &'static str {
    if value {
        "True"
    } else {
        "False"
    }
}

fn json_py_str(value: &Json) -> String {
    match value {
        Json::Null => "None".to_string(),
        Json::Bool(true) => "True".to_string(),
        Json::Bool(false) => "False".to_string(),
        Json::Num(number) => number.to_string(),
        Json::Int(number) => number.to_string(),
        Json::UInt(number) => number.to_string(),
        Json::Str(text) => text.clone(),
        Json::Arr(items) => format!(
            "[{}]",
            items
                .iter()
                .map(json_py_repr)
                .collect::<Vec<_>>()
                .join(", ")
        ),
        Json::Obj(members) => format!(
            "{{{}}}",
            members
                .iter()
                .map(|(key, value)| format!("'{}': {}", key, json_py_repr(value)))
                .collect::<Vec<_>>()
                .join(", ")
        ),
    }
}

fn json_py_repr(value: &Json) -> String {
    match value {
        Json::Null => "None".to_string(),
        Json::Bool(true) => "True".to_string(),
        Json::Bool(false) => "False".to_string(),
        Json::Num(number) => number.to_string(),
        Json::Int(number) => number.to_string(),
        Json::UInt(number) => number.to_string(),
        Json::Str(text) => {
            let escaped = text.replace('\\', "\\\\").replace('\'', "\\'");
            format!("'{escaped}'")
        }
        other => json_py_str(other),
    }
}

fn py_list_of_strings(items: &[String]) -> String {
    format!(
        "[{}]",
        items
            .iter()
            .map(|item| format!("'{}'", item.replace('\\', "\\\\").replace('\'', "\\'")))
            .collect::<Vec<_>>()
            .join(", ")
    )
}

// ---------------------------------------------------------------------------
// Digests and bytes
// ---------------------------------------------------------------------------

fn sha256_bytes(data: &[u8]) -> String {
    sha256::hex(data)
}

fn sha256_file(path: &Path) -> Result<String, String> {
    sha256::hex_file(path)
}

fn read_u16(data: &[u8], offset: usize, big: bool) -> Result<u16, String> {
    let bytes: [u8; 2] = data
        .get(offset..offset + 2)
        .ok_or_else(|| "unpack requires a buffer of 2 bytes".to_string())?
        .try_into()
        .map_err(|_| "unpack failed".to_string())?;
    Ok(if big {
        u16::from_be_bytes(bytes)
    } else {
        u16::from_le_bytes(bytes)
    })
}

fn read_u32(data: &[u8], offset: usize, big: bool) -> Result<u32, String> {
    let bytes: [u8; 4] = data
        .get(offset..offset + 4)
        .ok_or_else(|| "unpack requires a buffer of 4 bytes".to_string())?
        .try_into()
        .map_err(|_| "unpack failed".to_string())?;
    Ok(if big {
        u32::from_be_bytes(bytes)
    } else {
        u32::from_le_bytes(bytes)
    })
}

fn read_u64(data: &[u8], offset: usize, big: bool) -> Result<u64, String> {
    let bytes: [u8; 8] = data
        .get(offset..offset + 8)
        .ok_or_else(|| "unpack requires a buffer of 8 bytes".to_string())?
        .try_into()
        .map_err(|_| "unpack failed".to_string())?;
    Ok(if big {
        u64::from_be_bytes(bytes)
    } else {
        u64::from_le_bytes(bytes)
    })
}

pub fn elf_section(data: &[u8], wanted: &str) -> Result<(usize, usize), String> {
    if data.len() < 6 || &data[..4] != b"\x7fELF" {
        return Err("not an ELF object".to_string());
    }
    let is64 = data[4] == 2;
    let big = data[5] != 1;
    let (e_shoff, e_shentsize, e_shnum, e_shstrndx) = if is64 {
        (
            read_u64(data, 0x28, big)? as usize,
            read_u16(data, 0x3A, big)? as usize,
            read_u16(data, 0x3C, big)? as usize,
            read_u16(data, 0x3E, big)? as usize,
        )
    } else {
        (
            read_u32(data, 0x20, big)? as usize,
            read_u16(data, 0x2E, big)? as usize,
            read_u16(data, 0x30, big)? as usize,
            read_u16(data, 0x32, big)? as usize,
        )
    };
    let header = |index: usize| -> Result<(usize, usize, usize), String> {
        let off = e_shoff
            .checked_add(index.checked_mul(e_shentsize).ok_or("overflow")?)
            .ok_or("overflow")?;
        if is64 {
            let name = read_u32(data, off, big)? as usize;
            let offset = read_u64(data, off + 24, big)? as usize;
            let size = read_u64(data, off + 32, big)? as usize;
            Ok((name, offset, size))
        } else {
            let name = read_u32(data, off, big)? as usize;
            let offset = read_u32(data, off + 16, big)? as usize;
            let size = read_u32(data, off + 20, big)? as usize;
            Ok((name, offset, size))
        }
    };
    let (_n, str_off, str_size) = header(e_shstrndx)?;
    let table = data
        .get(str_off..str_off.saturating_add(str_size))
        .ok_or_else(|| "unpack requires a buffer".to_string())?;
    for index in 0..e_shnum {
        let (name_off, offset, size) = header(index)?;
        if name_off > table.len() {
            continue;
        }
        let tail = &table[name_off..];
        let end = tail
            .iter()
            .position(|byte| *byte == 0)
            .unwrap_or(tail.len());
        let name = String::from_utf8_lossy(&tail[..end]).into_owned();
        if name == wanted {
            return Ok((offset, size));
        }
    }
    Err(format!("ELF section {wanted:?} not found"))
}

#[derive(Clone)]
pub struct Facts {
    pub path: String,
    pub section: String,
    pub offset: i64,
    pub old_byte: i64,
    pub new_byte: i64,
    pub original_sha256: String,
    pub modified_sha256: String,
    pub original_bytes: i64,
    pub modified_bytes: i64,
}

impl Facts {
    fn to_json(&self) -> Json {
        jo(vec![
            ("path", js(&self.path)),
            ("section", js(&self.section)),
            ("offset", ji(self.offset)),
            ("old_byte", ji(self.old_byte)),
            ("new_byte", ji(self.new_byte)),
            ("original_sha256", js(&self.original_sha256)),
            ("modified_sha256", js(&self.modified_sha256)),
            ("original_bytes", ji(self.original_bytes)),
            ("modified_bytes", ji(self.modified_bytes)),
        ])
    }
}

pub fn controlled_flip(object_path: &Path) -> Result<Facts, String> {
    let original = fs::read(object_path)
        .map_err(|error| format!("cannot read {}: {error}", object_path.display()))?;
    let original_sha = sha256_bytes(&original);
    let mut data = original.clone();
    let (offset, size) = elf_section(&data, ".text")?;
    if size < 1 {
        return Err(".text section is empty".to_string());
    }
    let old_byte = *data
        .get(offset)
        .ok_or_else(|| "byte offset out of range".to_string())?;
    let new_byte = old_byte ^ 0xFF;
    data[offset] = new_byte;
    fs::write(object_path, &data)
        .map_err(|error| format!("cannot write {}: {error}", object_path.display()))?;
    Ok(Facts {
        path: "bundle/object.o".to_string(),
        section: ".text".to_string(),
        offset: offset as i64,
        old_byte: old_byte as i64,
        new_byte: new_byte as i64,
        original_sha256: original_sha,
        modified_sha256: sha256_bytes(&data),
        original_bytes: original.len() as i64,
        modified_bytes: data.len() as i64,
    })
}

// ---------------------------------------------------------------------------
// Path helpers and sanitisation
// ---------------------------------------------------------------------------

fn lexical_clean(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for component in path.components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => {
                if !out.pop() {
                    out.push("..");
                }
            }
            other => out.push(other.as_os_str()),
        }
    }
    if out.as_os_str().is_empty() {
        PathBuf::from(".")
    } else {
        out
    }
}

fn abspath(path: &Path) -> PathBuf {
    if path.is_absolute() {
        lexical_clean(path)
    } else {
        let cwd = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
        lexical_clean(&cwd.join(path))
    }
}

fn relpath(target: &Path, base: &Path) -> String {
    let target_abs = abspath(target);
    let base_abs = abspath(base);
    let target_parts: Vec<_> = target_abs
        .components()
        .filter(|component| !matches!(component, Component::CurDir))
        .collect();
    let base_parts: Vec<_> = base_abs
        .components()
        .filter(|component| !matches!(component, Component::CurDir))
        .collect();
    let mut common = 0;
    while common < target_parts.len()
        && common < base_parts.len()
        && target_parts[common] == base_parts[common]
    {
        common += 1;
    }
    let mut parts: Vec<String> = Vec::new();
    for _ in common..base_parts.len() {
        parts.push("..".to_string());
    }
    for component in &target_parts[common..] {
        parts.push(component.as_os_str().to_string_lossy().into_owned());
    }
    if parts.is_empty() {
        ".".to_string()
    } else {
        parts.join("/")
    }
}

fn path_display_raw(path: &Path) -> String {
    let text = path.to_string_lossy().into_owned();
    if text == "./" {
        return ".".to_string();
    }
    text.strip_prefix("./").unwrap_or(&text).to_string()
}

pub fn sanitize_tokens(workspace_text: &str, repo_root: &Path) -> Vec<String> {
    let ws_path = PathBuf::from(workspace_text);
    let ws = path_display_raw(&ws_path);
    let rel = relpath(&ws_path, repo_root);
    let mut tokens = vec![ws];
    if !rel.is_empty() && rel != "." && !tokens.contains(&rel) {
        tokens.push(rel);
    }
    tokens
}

pub fn sanitize(text: &str, tokens: &[String]) -> String {
    let mut out = text.to_string();
    for token in tokens {
        if !token.is_empty() {
            out = out.replace(token, WS_TOKEN);
        }
    }
    out
}

// ---------------------------------------------------------------------------
// Tool invocation
// ---------------------------------------------------------------------------

struct ToolResult {
    exit_code: i32,
    output: String,
}

fn run_tool(tool_args: &[String], cwd: &Path) -> Result<ToolResult, String> {
    let (exit_code, output) = run_native_bin("evidence_dimensions", tool_args, Some(cwd))?;
    Ok(ToolResult { exit_code, output })
}

fn expects_pass(result: &ToolResult) -> bool {
    result.exit_code == 0 && result.output.contains("admitted 1")
}

fn expects_bundle_refusal(result: &ToolResult) -> bool {
    result.exit_code != 0
        && result
            .output
            .contains("evidence-bundle-file-sha256-mismatch:object.o")
}

fn expects_admission_refusal(result: &ToolResult) -> bool {
    result.exit_code != 0 && result.output.contains("artifact:sha256-mismatch")
}

fn refusal_lines(output: &str, needle: &str) -> Vec<String> {
    output
        .lines()
        .filter(|line| line.contains(needle))
        .map(|line| line.trim().to_string())
        .collect()
}

// ---------------------------------------------------------------------------
// Filesystem helpers
// ---------------------------------------------------------------------------

fn copy_dir_recursive(src: &Path, dst: &Path) -> Result<(), String> {
    fs::create_dir_all(dst).map_err(|error| format!("cannot create {}: {error}", dst.display()))?;
    let entries =
        fs::read_dir(src).map_err(|error| format!("cannot list {}: {error}", src.display()))?;
    for entry in entries {
        let entry = entry.map_err(|error| format!("cannot read dir entry: {error}"))?;
        let source = entry.path();
        let target = dst.join(entry.file_name());
        let file_type = entry
            .file_type()
            .map_err(|error| format!("cannot stat {}: {error}", source.display()))?;
        if file_type.is_dir() {
            copy_dir_recursive(&source, &target)?;
        } else if file_type.is_symlink() {
            let resolved = fs::canonicalize(&source)
                .map_err(|error| format!("cannot resolve {}: {error}", source.display()))?;
            if resolved.is_dir() {
                copy_dir_recursive(&resolved, &target)?;
            } else {
                fs::copy(&resolved, &target)
                    .map_err(|error| format!("cannot copy {}: {error}", source.display()))?;
            }
        } else {
            fs::copy(&source, &target)
                .map_err(|error| format!("cannot copy {}: {error}", source.display()))?;
        }
    }
    Ok(())
}

pub fn build_probe_record(
    observation_path: &Path,
    artifact_path: &Path,
    out_path: &Path,
) -> Result<Json, String> {
    let raw = fs::read(observation_path)
        .map_err(|error| format!("cannot read {}: {error}", observation_path.display()))?;
    let mut record =
        json::parse_exact(&raw).map_err(|error| format!("invalid observation JSON: {error}"))?;
    let absolute = abspath(artifact_path).to_string_lossy().into_owned();
    {
        let object = record
            .as_obj_mut()
            .ok_or_else(|| "observation is not an object".to_string())?;
        let artifact = object
            .entry("artifact".to_string())
            .or_insert_with(|| Json::Obj(std::collections::BTreeMap::new()));
        let artifact_map = artifact
            .as_obj_mut()
            .ok_or_else(|| "observation artifact is not an object".to_string())?;
        artifact_map.insert("path".to_string(), js(&absolute));
    }
    let pretty = json::encode_pretty(&record, 1);
    fs::write(out_path, pretty)
        .map_err(|error| format!("cannot write {}: {error}", out_path.display()))?;
    Ok(record)
}

// ---------------------------------------------------------------------------
// The demonstration
// ---------------------------------------------------------------------------

struct DemoFailure {
    message: String,
    log: Option<Json>,
}

struct Demo {
    ws: PathBuf,
    ws_text: String,
    repo: PathBuf,
    tokens: Vec<String>,
    bundle: PathBuf,
    pristine: PathBuf,
    modified_dir: PathBuf,
    steps: Vec<Json>,
    facts: Option<Facts>,
}

impl Demo {
    fn add(&mut self, mut step: Json) -> Json {
        if let Some(object) = step.as_obj_mut() {
            if let Some(argv) = object.get_mut("display_argv") {
                if let Json::Arr(items) = argv {
                    for item in items {
                        if let Json::Str(text) = item {
                            *text = sanitize(text, &self.tokens);
                        }
                    }
                }
            }
            if let Some(Json::Str(output)) = object.get_mut("output") {
                *output = sanitize(output, &self.tokens);
            }
        }
        self.steps.push(step.clone());
        step
    }

    fn partial_log(&self) -> Json {
        jo(vec![
            ("schema", js("tekmerion.e2e-demo-log/1")),
            ("task", js(TASK)),
            ("workspace", js(&self.ws_text)),
            ("boundary", js(BOUNDARY)),
            (
                "run",
                jo(vec![
                    ("schema", js("tekmerion.e2e-demo-run/1")),
                    ("task", js(TASK)),
                    ("workspace_token", js(WS_TOKEN)),
                    (
                        "controlled_defect",
                        self.facts
                            .as_ref()
                            .map(Facts::to_json)
                            .unwrap_or(Json::Null),
                    ),
                    ("steps", jarr(self.steps.clone())),
                ]),
            ),
            ("outcome", js("FAIL")),
        ])
    }

    fn tool_step(
        &mut self,
        sid: &str,
        description: &str,
        display_argv: &[String],
        tool_args: &[String],
        predicate: fn(&ToolResult) -> bool,
    ) -> Result<Json, DemoFailure> {
        let result = run_tool(tool_args, &self.repo).map_err(|message| DemoFailure {
            message,
            log: Some(self.partial_log()),
        })?;
        let ok = predicate(&result);
        let tool_name = if display_argv.len() > 1 {
            display_argv[1].clone()
        } else {
            display_argv.first().cloned().unwrap_or_default()
        };
        let step = self.add(jo(vec![
            ("id", js(sid)),
            ("description", js(description)),
            ("kind", js("tool")),
            ("tool", js(tool_name)),
            (
                "display_argv",
                jarr(display_argv.iter().cloned().map(|arg| js(arg)).collect()),
            ),
            ("exit_code", ji(result.exit_code as i64)),
            ("ok", jb(ok)),
            ("output", js(&result.output)),
        ]));
        if !ok {
            return Err(DemoFailure {
                message: format!(
                    "step '{}' did not meet its expectation (exit={})",
                    sid, result.exit_code
                ),
                log: Some(self.partial_log()),
            });
        }
        Ok(step)
    }

    fn display_tool_args(extra: &[String]) -> Vec<String> {
        let mut out = vec![
            "python3".to_string(),
            "tools/evidence_dimensions.py".to_string(),
        ];
        out.extend(extra.iter().cloned());
        out
    }

    fn run(&mut self, with_kernel: bool, kernel_timeout: i64) -> Result<Json, DemoFailure> {
        let fail = |message: String, this: &Demo| DemoFailure {
            message,
            log: Some(this.partial_log()),
        };
        if self.bundle.exists() {
            fs::remove_dir_all(&self.bundle)
                .map_err(|error| fail(format!("cannot remove bundle: {error}"), self))?;
        }
        if self.pristine.exists() {
            fs::remove_dir_all(&self.pristine)
                .map_err(|error| fail(format!("cannot remove pristine: {error}"), self))?;
        }
        if self.modified_dir.exists() {
            fs::remove_dir_all(&self.modified_dir)
                .map_err(|error| fail(format!("cannot remove modified: {error}"), self))?;
        }

        // STEP 1-2: copy the real bundle (real bytes).
        let source_bundle = self.repo.join(BUNDLE_REL);
        copy_dir_recursive(&source_bundle, &self.bundle).map_err(|message| fail(message, self))?;
        fs::create_dir_all(&self.pristine)
            .map_err(|error| fail(format!("cannot create pristine: {error}"), self))?;
        fs::create_dir_all(&self.modified_dir)
            .map_err(|error| fail(format!("cannot create modified: {error}"), self))?;
        fs::copy(
            source_bundle.join("object.o"),
            self.pristine.join("object.o"),
        )
        .map_err(|error| fail(format!("cannot copy object.o: {error}"), self))?;
        let original_sha =
            sha256_file(&self.pristine.join("object.o")).map_err(|message| fail(message, self))?;
        let original_bytes = fs::metadata(self.pristine.join("object.o"))
            .map_err(|error| fail(format!("cannot stat object.o: {error}"), self))?
            .len() as i64;
        self.add(jo(vec![
            ("id", js("copy-bundle")),
            (
                "description",
                js("copy the real tracked bundle into the workspace"),
            ),
            ("kind", js("orchestration")),
            ("tool", js("shutil.copytree")),
            ("exit_code", ji(0)),
            ("ok", jb(true)),
            (
                "observed",
                js(format!("bundle copied; object.o sha256 {original_sha}")),
            ),
        ]));

        // STEP 3: check-bundle on the pristine copy (real tool).
        let bundle_text = self.bundle.to_string_lossy().into_owned();
        let manifest_text = self
            .bundle
            .join("MANIFEST.json")
            .to_string_lossy()
            .into_owned();
        let check_args = vec![
            "--check-bundle".to_string(),
            bundle_text.clone(),
            manifest_text.clone(),
        ];
        let check_display = Self::display_tool_args(&check_args);
        self.tool_step(
            "check-bundle-pristine",
            "re-verify every file against MANIFEST.json (pristine copy)",
            &check_display,
            &check_args,
            expects_pass,
        )?;

        // STEP 4: admit the real bound observation (real tool, real record).
        let observation = self.repo.join(OBS_REL);
        let observation_text = observation.to_string_lossy().into_owned();
        let admit_args = vec!["--admit-observation".to_string(), observation_text];
        let admit_display =
            Self::display_tool_args(&["--admit-observation".to_string(), OBS_REL.to_string()]);
        self.tool_step(
            "admit-observation-real",
            "recompute and admit the real bound observation record",
            &admit_display,
            &admit_args,
            expects_pass,
        )?;

        // STEP 5: the copied object agrees with the manifest and the observation.
        let manifest_raw = fs::read(self.bundle.join("MANIFEST.json"))
            .map_err(|error| fail(format!("cannot read manifest: {error}"), self))?;
        let manifest = json::parse_exact(&manifest_raw)
            .map_err(|error| fail(format!("invalid manifest JSON: {error}"), self))?;
        let observation_raw = fs::read(&observation)
            .map_err(|error| fail(format!("cannot read observation: {error}"), self))?;
        let observation_doc = json::parse_exact(&observation_raw)
            .map_err(|error| fail(format!("invalid observation JSON: {error}"), self))?;
        let manifest_object = text_of(field(field(&manifest, "digests"), "object_sha256"));
        let observation_object = text_of(field(field(&observation_doc, "artifact"), "sha256"));
        let consistent = original_sha == manifest_object && manifest_object == observation_object;
        self.add(jo(vec![
            ("id", js("bind-object-digests")),
            (
                "description",
                js("object digest agrees across copy, manifest and observation"),
            ),
            ("kind", js("bytes")),
            ("tool", js("hashlib.sha256")),
            ("exit_code", ji(if consistent { 0 } else { 1 })),
            ("ok", jb(consistent)),
            (
                "observed",
                js(format!(
                    "copy={original_sha} manifest={manifest_object} observation={observation_object}"
                )),
            ),
        ]));
        if !consistent {
            return Err(fail(
                "object digest disagrees across copy/manifest/observation".to_string(),
                self,
            ));
        }

        // STEP 6-8: controlled defect (real byte change), retain the modified copy.
        let facts = controlled_flip(&self.bundle.join("object.o"))
            .map_err(|message| fail(message, self))?;
        fs::copy(
            self.bundle.join("object.o"),
            self.modified_dir.join("object.o"),
        )
        .map_err(|error| fail(format!("cannot copy modified object: {error}"), self))?;
        let observed = format!(
            ".text offset {}: 0x{:02x} -> 0x{:02x}; {} -> {}",
            facts.offset,
            facts.old_byte,
            facts.new_byte,
            facts.original_sha256,
            facts.modified_sha256
        );
        self.add(jo(vec![
            ("id", js("controlled-defect")),
            (
                "description",
                js("flip one byte of .text in the copied object.o"),
            ),
            ("kind", js("bytes")),
            ("tool", js("demo.controlled_flip")),
            ("exit_code", ji(0)),
            ("ok", jb(true)),
            ("observed", js(observed)),
        ]));
        let facts_ref = facts.clone();
        self.facts = Some(facts);

        // STEP 9: check-bundle on the modified copy must be refused by the tool.
        let bundle_refusal = self.tool_step(
            "check-bundle-modified",
            "re-verify the modified copy; the real tool must refuse",
            &check_display,
            &check_args,
            expects_bundle_refusal,
        )?;

        // STEP 10-11: admit a probe record that points at the modified object.
        let probe = self.ws.join("probe-record.json");
        build_probe_record(&observation, &self.bundle.join("object.o"), &probe)
            .map_err(|message| fail(message, self))?;
        let probe_text = probe.to_string_lossy().into_owned();
        let probe_args = vec!["--admit-observation".to_string(), probe_text.clone()];
        let probe_display = Self::display_tool_args(&probe_args);
        let admission_refusal = self.tool_step(
            "admit-observation-probe-modified",
            "re-admit against the modified copy; the real tool must refuse",
            &probe_display,
            &probe_args,
            expects_admission_refusal,
        )?;

        // STEP 12 (optional): real kernel re-check of the modified object.
        let kernel = self.run_kernel(with_kernel, kernel_timeout);
        let kernel_ok = field(&kernel, "ok").as_bool() == Some(true);
        let kernel_exit = field(&kernel, "exit_code").clone();
        self.add(jo(vec![
            ("id", js("kernel-recheck")),
            (
                "description",
                js("real sealed_capture re-check of the modified object (optional)"),
            ),
            ("kind", js(if with_kernel { "tool" } else { "skipped" })),
            ("tool", js("tools/sealed_capture.sh")),
            ("exit_code", kernel_exit),
            ("ok", jb(kernel_ok)),
            ("output", field(&kernel, "output").clone()),
            ("observed", field(&kernel, "observed").clone()),
        ]));
        if !kernel_ok {
            return Err(fail(
                "kernel re-check did not refuse the modified object".to_string(),
                self,
            ));
        }

        // STEP 13: write the immutable run record that the event will bind.
        let manifest_sha256 = sha256_file(&self.bundle.join("MANIFEST.json"))
            .map_err(|message| fail(message, self))?;
        let observation_sha256 =
            sha256_file(&observation).map_err(|message| fail(message, self))?;
        let run_doc = jo(vec![
            ("schema", js("tekmerion.e2e-demo-run/1")),
            ("task", js(TASK)),
            ("workspace_token", js(WS_TOKEN)),
            (
                "source",
                jo(vec![
                    ("bundle", js(BUNDLE_REL)),
                    ("manifest_sha256", js(&manifest_sha256)),
                    ("observation_sha256", js(&observation_sha256)),
                    ("object_sha256", js(&original_sha)),
                    ("object_bytes", ji(original_bytes)),
                ]),
            ),
            ("controlled_defect", facts_ref.to_json()),
            ("steps", jarr(self.steps.clone())),
        ]);
        let run_path = self.ws.join("demo-run.json");
        fs::write(&run_path, format!("{}\n", json::encode_pretty(&run_doc, 1)))
            .map_err(|error| fail(format!("cannot write demo-run.json: {error}"), self))?;
        let run_sha = sha256_file(&run_path).map_err(|message| fail(message, self))?;

        // STEP 14: record the FailureEvent through the real store API.
        let outcome = jo(vec![
            ("type", js("representation_mismatch")),
            ("expected", js(&facts_ref.original_sha256)),
            ("actual", js(&facts_ref.modified_sha256)),
        ]);
        let derived = failure_store::classify(&outcome).map_err(|error| fail(error.0, self))?;
        let tool_step_count = self
            .steps
            .iter()
            .filter(|step| field(step, "kind").as_str() == Some("tool"))
            .count() as i64;
        let demo_script_path = {
            let source = self.repo.join("src/tools/dev_e2e_demo_demo.rs");
            if source.is_file() {
                source
            } else {
                std::env::current_exe().unwrap_or_else(|_| source)
            }
        };
        let demo_script_sha = sha256_file(&demo_script_path)
            .map_err(|error| fail(format!("cannot hash demo script: {error}"), self))?;
        let provenance = jarr(vec![
            jo(vec![
                ("role", js("demo-log")),
                ("path", js("demo-run.json")),
                ("sha256", js(&run_sha)),
            ]),
            jo(vec![
                ("role", js("artifact-pristine")),
                ("path", js("pristine/object.o")),
                ("sha256", js(&facts_ref.original_sha256)),
            ]),
            jo(vec![
                ("role", js("artifact-modified")),
                ("path", js("modified/object.o")),
                ("sha256", js(&facts_ref.modified_sha256)),
            ]),
            jo(vec![
                ("role", js("demo-script")),
                ("path", js(demo_script_path.to_string_lossy().into_owned())),
                ("sha256", js(&demo_script_sha)),
            ]),
            jo(vec![
                ("role", js("source-observation")),
                (
                    "path",
                    js(abspath(&observation).to_string_lossy().into_owned()),
                ),
                ("sha256", js(&observation_sha256)),
            ]),
        ]);
        let bundle_refusal_output = text_of(field(&bundle_refusal, "output"));
        let admission_refusal_output = text_of(field(&admission_refusal, "output"));
        let event_body = jo(vec![
            ("schema", js(failure_store::SCHEMA_EVENT)),
            ("record_class", js("observation")),
            ("recorded_at", js(DEMO_RECORDED_AT)),
            ("attempt", js(format!("{TASK}/e2e-demo"))),
            ("parent", Json::Null),
            (
                "obligation",
                js("demonstrate invalidation and restoration of the accepted x86 bignum_madd artifact through the real evidence/admission/failure path"),
            ),
            (
                "context",
                js("x86; compiled-object; development-only end-to-end demo; boundary: no new proof and no new kernel verdict"),
            ),
            (
                "backend",
                js("tools/evidence_dimensions.py (--check-bundle, --admit-observation)"),
            ),
            (
                "before",
                jo(vec![(
                    "state",
                    js(format!(
                        "bundle admitted and the real observation admitted 1; object sha256 {}",
                        facts_ref.original_sha256
                    )),
                )]),
            ),
            ("outcome", outcome.clone()),
            (
                "operation",
                jo(vec![
                    (
                        "name",
                        js("re-run the real evidence tools against a one-byte-modified object copy"),
                    ),
                    (
                        "detail",
                        js(format!(
                            "flipped ELF .text byte at offset {}: 0x{:02x} -> 0x{:02x}",
                            facts_ref.offset, facts_ref.old_byte, facts_ref.new_byte
                        )),
                    ),
                ]),
            ),
            (
                "dependencies",
                jarr(vec![jo(vec![
                    (
                        "obligation",
                        js("accepted evidence bundle and bound observation"),
                    ),
                    (
                        "description",
                        js("MANIFEST.json and the bound observation are the real committed inputs; the modified copy is derived from them"),
                    ),
                ])]),
            ),
            (
                "cost",
                jo(vec![
                    ("wall_millis", Json::Null),
                    ("memory_bytes", Json::Null),
                    ("steps", ji(tool_step_count)),
                ]),
            ),
            ("provenance", provenance),
            (
                "retention",
                jo(vec![
                    ("tier", js("structured")),
                    ("artifact", js("modified/object.o")),
                ]),
            ),
            (
                "replay",
                jo(vec![
                    ("status", js("artifact-retained")),
                    (
                        "artifacts",
                        jarr(vec![jo(vec![
                            ("path", js("modified/object.o")),
                            ("sha256", js(&facts_ref.modified_sha256)),
                        ])]),
                    ),
                    (
                        "note",
                        js("the modified object is retained; re-run the demo to reproduce the byte flip and the tool refusals"),
                    ),
                ]),
            ),
            (
                "observation",
                jo(vec![
                    ("status", js("refused")),
                    ("tool", js("tools/evidence_dimensions.py --admit-observation")),
                    (
                        "exit_code",
                        field(&admission_refusal, "exit_code").clone(),
                    ),
                    (
                        "bundle_refusal",
                        jarr(
                            refusal_lines(
                                &bundle_refusal_output,
                                "evidence-bundle-file-sha256-mismatch",
                            )
                            .into_iter()
                            .map(|line| js(line))
                            .collect(),
                        ),
                    ),
                    (
                        "admission_refusal",
                        jarr(
                            refusal_lines(&admission_refusal_output, "artifact:sha256-mismatch")
                                .into_iter()
                                .map(|line| js(line))
                                .collect(),
                        ),
                    ),
                    (
                        "original_object_sha256",
                        js(&facts_ref.original_sha256),
                    ),
                    (
                        "modified_object_sha256",
                        js(&facts_ref.modified_sha256),
                    ),
                    ("byte_offset", ji(facts_ref.offset)),
                    ("old_byte", js(format!("0x{:02x}", facts_ref.old_byte))),
                    ("new_byte", js(format!("0x{:02x}", facts_ref.new_byte))),
                ]),
            ),
            (
                "epistemic",
                jo(vec![
                    ("category", js(derived.category)),
                    ("logical_invalidity", jb(derived.logical_invalidity)),
                    (
                        "note",
                        js("a representation mismatch concerns the artifact bytes, not truth; the accepted theorem about the original object is not refuted, and the modified object was never proven"),
                    ),
                ]),
            ),
        ]);

        let store = FailureStore::new(self.ws.join("failures"), Some(self.ws.clone()));
        let (event_id, added) = store
            .add_event(&event_body)
            .map_err(|error| fail(error.0, self))?;
        let verify_problems = store.verify();
        let event_ok = verify_problems.is_empty();
        let problems_text = py_list_of_strings(&verify_problems);
        self.add(jo(vec![
            ("id", js("record-failure-event")),
            (
                "description",
                js("record the failure via the real dev/failure_store API"),
            ),
            ("kind", js("store")),
            ("tool", js("dev/failure_store/store.py")),
            ("exit_code", ji(if event_ok { 0 } else { 1 })),
            ("ok", jb(event_ok)),
            (
                "observed",
                js(format!(
                    "event id {event_id} added={}; store.verify problems={problems_text}",
                    py_bool(added)
                )),
            ),
        ]));
        if !event_ok {
            return Err(fail(
                format!("failure store verify reported problems: {problems_text}"),
                self,
            ));
        }

        // STEP 15: restore the original bytes and re-verify with the real tools.
        fs::copy(self.pristine.join("object.o"), self.bundle.join("object.o"))
            .map_err(|error| fail(format!("cannot restore object.o: {error}"), self))?;
        let restored_sha =
            sha256_file(&self.bundle.join("object.o")).map_err(|message| fail(message, self))?;
        self.tool_step(
            "check-bundle-restored",
            "re-verify the restored copy (real tool, real admitted 1)",
            &check_display,
            &check_args,
            expects_pass,
        )?;
        self.tool_step(
            "admit-observation-probe-restored",
            "re-admit against the restored copy (real tool, real admitted 1)",
            &probe_display,
            &probe_args,
            expects_pass,
        )?;

        // STEP 16: assemble the final log.
        let restoration_steps: Vec<Json> = self
            .steps
            .iter()
            .filter(|step| {
                field(step, "id")
                    .as_str()
                    .map(|id| id.ends_with("restored"))
                    .unwrap_or(false)
            })
            .cloned()
            .collect();
        let store_verify = if event_ok {
            js("ok")
        } else {
            js(problems_text)
        };
        Ok(jo(vec![
            ("schema", js("tekmerion.e2e-demo-log/1")),
            ("task", js(TASK)),
            ("workspace", js(&self.ws_text)),
            ("boundary", js(BOUNDARY)),
            ("run", run_doc),
            (
                "failure_event",
                jo(vec![
                    ("id", js(&event_id)),
                    ("address_sha256", js(&event_id)),
                    ("added", jb(added)),
                    ("body", event_body),
                    ("store_verify", store_verify),
                ]),
            ),
            (
                "restoration",
                jo(vec![
                    ("original_sha256", js(&facts_ref.original_sha256)),
                    ("restored_sha256", js(&restored_sha)),
                    ("restored", jb(restored_sha == facts_ref.original_sha256)),
                    ("steps", jarr(restoration_steps)),
                ]),
            ),
            ("outcome", js("PASS")),
        ]))
    }

    fn run_kernel(&self, with_kernel: bool, kernel_timeout: i64) -> Json {
        if !with_kernel {
            return jo(vec![
                ("ok", jb(true)),
                ("exit_code", Json::Null),
                ("output", js("")),
                (
                    "observed",
                    js("skipped (pass --with-kernel to run the real kernel re-check)"),
                ),
            ]);
        }
        // Run the real capped sealed-capture re-check only when explicitly
        // requested. Tests never pass --with-kernel (no proof/kernel build).
        let modified = self.ws.join("modified").join("object.o");
        let workdir = self.ws.join("kernel");
        let statement = self.repo.join(
            "research/axis-a/observations/x86__bignum_madd__BIGNUM_MADD_CORRECT/statement.txt",
        );
        let answer = self
            .repo
            .join("research/axis-a/observations/x86__bignum_madd__BIGNUM_MADD_CORRECT/answer.fed");
        let library_dir = self.repo.join(".bench/xcii34/gen");
        let cap_tool = self.repo.join("tools/cap.sh");
        let sealed_capture = self.repo.join("tools/sealed_capture.sh");
        let real_argv = vec![
            "--timeout".to_string(),
            kernel_timeout.to_string(),
            KERNEL_CAP.to_string(),
            "--".to_string(),
            sealed_capture.to_string_lossy().into_owned(),
            "--task".to_string(),
            TASK.to_string(),
            "--arch".to_string(),
            "x86".to_string(),
            "--statement".to_string(),
            statement.to_string_lossy().into_owned(),
            "--library-dir".to_string(),
            library_dir.to_string_lossy().into_owned(),
            "--answer".to_string(),
            answer.to_string_lossy().into_owned(),
            "--object".to_string(),
            modified.to_string_lossy().into_owned(),
            "--cap".to_string(),
            KERNEL_CAP.to_string(),
            "--timeout".to_string(),
            kernel_timeout.to_string(),
            "--workdir".to_string(),
            workdir.to_string_lossy().into_owned(),
        ];
        let mut command = std::process::Command::new(&cap_tool);
        command.args(&real_argv).current_dir(&self.repo);
        command.stdout(std::process::Stdio::piped());
        {
            use std::os::unix::process::CommandExt;
            unsafe {
                command.pre_exec(|| {
                    if libc::dup2(libc::STDOUT_FILENO, libc::STDERR_FILENO) == -1 {
                        return Err(std::io::Error::last_os_error());
                    }
                    Ok(())
                });
            }
        }
        let (exit_code, output) = match command.output() {
            Ok(output) => {
                use std::os::unix::process::ExitStatusExt;
                let code = output
                    .status
                    .code()
                    .unwrap_or_else(|| -output.status.signal().unwrap_or(0));
                (code, String::from_utf8_lossy(&output.stdout).into_owned())
            }
            Err(error) => (1, format!("cannot run {}: {error}", cap_tool.display())),
        };
        let refused_markers = [
            "sealed: REFUSED",
            "sealed: refused",
            "COMPILE FAILED",
            "LINK FAILED",
            "===TACTIC EXCEPTION===",
        ];
        let refused =
            exit_code != 0 && refused_markers.iter().any(|marker| output.contains(marker));
        let tail_lines: Vec<&str> = output.trim().lines().rev().take(8).collect();
        let tail = tail_lines.into_iter().rev().collect::<Vec<_>>().join("\n");
        let tail_output = if tail.is_empty() {
            String::new()
        } else {
            format!("{tail}\n")
        };
        jo(vec![
            ("ok", jb(refused)),
            ("exit_code", ji(exit_code as i64)),
            ("output", js(tail_output)),
            (
                "observed",
                js(format!(
                    "exit={exit_code} refused={refused} (cap {KERNEL_CAP}, timeout {kernel_timeout}s)"
                )),
            ),
        ])
    }
}

// ---------------------------------------------------------------------------
// Audit trail and CLI
// ---------------------------------------------------------------------------

fn print_audit(log: &Json) {
    println!("{}", "=".repeat(78));
    println!("Tekmerion end-to-end evidence lifecycle demonstration (development only)");
    println!("{}", "=".repeat(78));
    println!("task:      {}", json_py_str(field(log, "task")));
    println!("workspace: {}", json_py_str(field(log, "workspace")));
    println!("boundary:  {}", json_py_str(field(log, "boundary")));
    println!();
    let run = field(log, "run");
    let defect = if run
        .get("controlled_defect")
        .map(|v| !v.is_null())
        .unwrap_or(false)
        && run
            .get("controlled_defect")
            .and_then(|v| v.as_obj())
            .map(|v| !v.is_empty())
            .unwrap_or(false)
    {
        field(run, "controlled_defect")
    } else {
        &Json::Null
    };
    if !defect.is_null() {
        println!("controlled defect (real byte change):");
        println!(
            "  {} {} offset {}: 0x{:02x} -> 0x{:02x}",
            json_py_str(field(defect, "path")),
            json_py_str(field(defect, "section")),
            field(defect, "offset").as_i64().unwrap_or(0),
            field(defect, "old_byte").as_i64().unwrap_or(0),
            field(defect, "new_byte").as_i64().unwrap_or(0)
        );
        println!(
            "  object sha256 {} -> {}",
            json_py_str(field(defect, "original_sha256")),
            json_py_str(field(defect, "modified_sha256"))
        );
        println!();
    }
    println!("steps:");
    let steps = field(run, "steps").as_array().unwrap_or(&[]);
    for step in steps {
        let status = if field(step, "ok").as_bool() == Some(true) {
            "ok"
        } else {
            "FAIL"
        };
        let code = step.get("exit_code");
        let code_text = match code {
            None | Some(Json::Null) => "-".to_string(),
            Some(value) => json_py_str(value),
        };
        let id = json_py_str(field(step, "id"));
        let tool = json_py_str(field(step, "tool"));
        println!("  [{status:>4}] {id:<34} rc={code_text:<4} {tool}");
        if let Some(observed) = step.get("observed") {
            let truthy = match observed {
                Json::Null => false,
                Json::Str(text) => !text.is_empty(),
                Json::Bool(value) => *value,
                Json::Int(value) => *value != 0,
                Json::UInt(value) => *value != 0,
                Json::Arr(items) => !items.is_empty(),
                Json::Obj(map) => !map.is_empty(),
                Json::Num(value) => *value != 0.0,
            };
            if truthy {
                println!("         {}", json_py_str(observed));
            }
        }
    }
    if let Some(event) = log.get("failure_event") {
        if event.as_obj().map(|m| !m.is_empty()).unwrap_or(false) {
            let body = field(event, "body");
            let outcome = field(body, "outcome");
            println!();
            println!("failure event (real dev/failure_store):");
            println!("  id:        {}", json_py_str(field(event, "id")));
            println!("  outcome:   {}", json_py_str(field(outcome, "type")));
            println!("  expected:  {}", json_py_str(field(outcome, "expected")));
            println!("  actual:    {}", json_py_str(field(outcome, "actual")));
            println!(
                "  category:  {}",
                json_py_str(field(field(body, "epistemic"), "category"))
            );
            let roles = field(body, "provenance")
                .as_array()
                .unwrap_or(&[])
                .iter()
                .map(|item| field(item, "role").clone())
                .collect::<Vec<_>>();
            println!("  provenance roles: {}", json_py_str(&Json::Arr(roles)));
            println!(
                "  store.verify: {}",
                json_py_str(field(event, "store_verify"))
            );
        }
    }
    if let Some(restoration) = log.get("restoration") {
        if restoration.as_obj().map(|m| !m.is_empty()).unwrap_or(false) {
            println!();
            println!("restoration (real tools, real bytes):");
            println!(
                "  restored object sha256: {}",
                json_py_str(field(restoration, "restored_sha256"))
            );
            println!(
                "  matches original:       {}",
                json_py_str(field(restoration, "restored"))
            );
            for step in field(restoration, "steps").as_array().unwrap_or(&[]) {
                let status = if field(step, "ok").as_bool() == Some(true) {
                    "ok"
                } else {
                    "FAIL"
                };
                println!(
                    "  [{status:>4}] {} rc={}",
                    json_py_str(field(step, "id")),
                    json_py_str(field(step, "exit_code"))
                );
            }
        }
    }
    println!();
    println!("OUTCOME: {}", json_py_str(field(log, "outcome")));
}

struct Cli {
    workspace: Option<String>,
    with_kernel: bool,
    kernel_timeout: i64,
    log: Option<String>,
    clean: bool,
}

fn parse_cli(args: &[String]) -> Result<Option<Cli>, i32> {
    let mut cli = Cli {
        workspace: None,
        with_kernel: false,
        kernel_timeout: KERNEL_TIMEOUT_DEFAULT,
        log: None,
        clean: false,
    };
    let mut index = 0;
    while index < args.len() {
        let arg = &args[index];
        let (name, inline) = match arg.split_once('=') {
            Some((name, value)) => (name, Some(value.to_string())),
            None => (arg.as_str(), None),
        };
        let mut take_value = |flag: &str| -> Result<String, i32> {
            if let Some(value) = inline.clone() {
                return Ok(value);
            }
            index += 1;
            if index >= args.len() {
                eprintln!("demo.py: error: argument {flag}: expected one argument");
                Err(2)
            } else {
                Ok(args[index].clone())
            }
        };
        match name {
            "--workspace" => cli.workspace = Some(take_value("--workspace")?),
            "--with-kernel" => cli.with_kernel = true,
            "--kernel-timeout" => {
                let raw = take_value("--kernel-timeout")?;
                cli.kernel_timeout = raw.parse::<i64>().map_err(|_| {
                    eprintln!(
                        "demo.py: error: argument --kernel-timeout: invalid int value: {raw:?}"
                    );
                    2
                })?;
            }
            "--log" => cli.log = Some(take_value("--log")?),
            "--clean" => cli.clean = true,
            "-h" | "--help" => {
                println!("usage: demo.py [-h] [--workspace WORKSPACE] [--with-kernel] [--kernel-timeout KERNEL_TIMEOUT] [--log LOG] [--clean]");
                return Ok(None);
            }
            other => {
                eprintln!("demo.py: error: unrecognized arguments: {other}");
                return Err(2);
            }
        }
        index += 1;
    }
    Ok(Some(cli))
}

fn temp_workspace() -> Result<PathBuf, String> {
    let base = std::env::temp_dir();
    let pid = std::process::id();
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_nanos())
        .unwrap_or(0);
    for attempt in 0..1000u32 {
        let path = base.join(format!("tekmerion-e2e-{pid}-{nanos}-{attempt}"));
        if !path.exists() {
            fs::create_dir_all(&path)
                .map_err(|error| format!("cannot create {}: {error}", path.display()))?;
            return Ok(path);
        }
    }
    Err("cannot allocate temporary workspace".to_string())
}

pub fn run_cli(argv: &[String]) -> i32 {
    let cli = match parse_cli(argv) {
        Ok(Some(cli)) => cli,
        Ok(None) => return 0,
        Err(code) => return code,
    };
    let repo = repo_root();
    let (ws, workspace_text, temporary) = match &cli.workspace {
        Some(raw) => {
            let ws = PathBuf::from(raw);
            if ws.exists() {
                let nonempty = fs::read_dir(&ws)
                    .map(|mut entries| entries.next().is_some())
                    .unwrap_or(false);
                if nonempty {
                    eprintln!("workspace is not empty: {}", ws.display());
                    return 2;
                }
            }
            if let Err(error) = fs::create_dir_all(&ws) {
                eprintln!("cannot create workspace {}: {error}", ws.display());
                return 1;
            }
            let text = path_display_raw(&ws);
            (ws, text, false)
        }
        None => match temp_workspace() {
            Ok(ws) => {
                let text = ws.to_string_lossy().into_owned();
                (ws, text, true)
            }
            Err(message) => {
                eprintln!("{message}");
                return 1;
            }
        },
    };
    let tokens = sanitize_tokens(&workspace_text, &repo);
    let mut demo = Demo {
        ws: ws.clone(),
        ws_text: workspace_text.clone(),
        repo: repo.clone(),
        tokens,
        bundle: ws.join("bundle"),
        pristine: ws.join("pristine"),
        modified_dir: ws.join("modified"),
        steps: Vec::new(),
        facts: None,
    };
    let result = demo.run(cli.with_kernel, cli.kernel_timeout);
    let (mut log, code) = match result {
        Ok(log) => (log, 0),
        Err(failure) => {
            let mut log = failure.log.unwrap_or_else(|| demo.partial_log());
            if let Some(object) = log.as_obj_mut() {
                object.insert("error".to_string(), js(&failure.message));
            }
            eprintln!("DEMO FAILED: {}", failure.message);
            (log, 1)
        }
    };
    print_audit(&log);
    let log_path = ws.join("demo-log.json");
    let log_text = format!("{}\n", json::encode_pretty(&log, 1));
    if let Err(error) = fs::write(&log_path, &log_text) {
        eprintln!("cannot write {}: {error}", log_path.display());
        return 1;
    }
    println!();
    println!("demo-log.json: {}", log_path.display());
    if let Some(copy_path) = &cli.log {
        if let Err(error) = fs::write(copy_path, &log_text) {
            eprintln!("cannot write {}: {error}", copy_path);
            return 1;
        }
        println!("demo-log.json copy: {copy_path}");
    }
    if temporary && cli.clean {
        let _ = fs::remove_dir_all(&ws);
        println!("workspace removed (--clean)");
    }
    let _ = &mut log;
    code
}

#[allow(dead_code)]
fn _read_all(path: &Path) -> Result<Vec<u8>, std::io::Error> {
    let mut file = fs::File::open(path)?;
    let mut buffer = Vec::new();
    file.read_to_end(&mut buffer)?;
    Ok(buffer)
}
