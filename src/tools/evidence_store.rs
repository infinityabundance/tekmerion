//! Native Rust port of `tools/evidence_store.py` (T11.131.4).
//!
//! Content-addressed chunked evidence store with deterministic Gear chunking,
//! manifests and lossless restore, verify/stats/index/lookup, bounded streaming
//! JSON/JSONL analysis, path policy refusals and codec support.
//!
//! Codecs: `none` is native; `zstd`, `xz` and `gzip` invoke the installed system
//! CLI binaries deterministically (stdin/stdout filters). Wire compatibility is
//! with standard frames; compressed byte streams are not claimed to be
//! byte-identical to Python's stdlib encoders (see receipt). SQLite index uses
//! the system `libsqlite3` C API (same 3.55.0 version as Python sqlite3).
//! **Not on the verdict path; no Python runtime dependency.**

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::fs::{self, File, OpenOptions};
use std::io::{Read, Write};
use std::os::raw::{c_char, c_int, c_void};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::OnceLock;

use sha2::{Digest as _, Sha256};

use crate::tools::failed_construction_benchmark::py_path_string;
use crate::tools::gov_util;
use crate::tools::measurement_util::{self, PValue};
use crate::tools::sha256;

pub const SCHEMA: &str = "tekmerion.evidence-store/1";
pub const SUMMARY_SCHEMA: &str = "tekmerion.evidence-stream-summary/1";
pub const STATS_SCHEMA: &str = "tekmerion.evidence-store-stats/1";

pub const MAX_COMMITTED_BLOB_BYTES: usize = 8 * 1024 * 1024;
pub const DEFAULT_MAX_INPUT_BYTES: i64 = 64 * 1024 * 1024;
pub const DEFAULT_CODEC: &str = "zstd";
pub const DEFAULT_CHUNK_MIN: i64 = 16 * 1024;
pub const DEFAULT_CHUNK_AVG_BITS: i64 = 16;
pub const DEFAULT_CHUNK_MAX: i64 = 128 * 1024;

static TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);

#[derive(Debug, Clone)]
pub struct EvidenceStoreError {
    pub code: String,
    pub message: String,
    pub exit_code: i32,
}

impl EvidenceStoreError {
    pub fn new(code: &str, message: impl Into<String>) -> Self {
        EvidenceStoreError {
            code: code.to_string(),
            message: message.into(),
            exit_code: 2,
        }
    }
    pub fn with_exit(code: &str, message: impl Into<String>, exit_code: i32) -> Self {
        EvidenceStoreError {
            code: code.to_string(),
            message: message.into(),
            exit_code,
        }
    }
}

impl std::fmt::Display for EvidenceStoreError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}: {}", self.code, self.message)
    }
}

impl std::error::Error for EvidenceStoreError {}

pub type EsResult<T> = Result<T, EvidenceStoreError>;

fn err<T>(code: &str, message: impl Into<String>) -> EsResult<T> {
    Err(EvidenceStoreError::new(code, message))
}

fn err_exit<T>(code: &str, message: impl Into<String>, exit_code: i32) -> EsResult<T> {
    Err(EvidenceStoreError::with_exit(code, message, exit_code))
}

pub fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn default_level(codec: &str) -> Option<i64> {
    match codec {
        "zstd" => Some(15),
        "xz" => Some(6),
        "gzip" => Some(6),
        "none" => Some(0),
        _ => None,
    }
}

// ---------------------------------------------------------------------------
// Path policy
// ---------------------------------------------------------------------------

fn path_forms(path: &Path, repo_root: &Path) -> BTreeSet<String> {
    let p = gov_util::abspath(path);
    let mut forms: BTreeSet<String> = BTreeSet::new();
    forms.insert(p.to_string_lossy().replace('\\', "/"));
    let rp = gov_util::realpath_py(&p);
    forms.insert(rp.to_string_lossy().replace('\\', "/"));
    let root = gov_util::abspath(repo_root)
        .to_string_lossy()
        .replace('\\', "/");
    let snapshot: Vec<String> = forms.iter().cloned().collect();
    for form in snapshot {
        if form == root {
            forms.insert(".".to_string());
        } else if let Some(rest) = form.strip_prefix(&format!("{root}/")) {
            forms.insert(rest.to_string());
        }
    }
    forms
}

fn segments(form: &str) -> Vec<&str> {
    form.split('/').collect()
}

pub fn is_forbidden_path(path: &Path, repo_root_opt: Option<&Path>) -> bool {
    let root = repo_root_opt.map(PathBuf::from).unwrap_or_else(repo_root);
    for form in path_forms(path, &root) {
        let segs = segments(&form);
        for i in 0..segs.len() {
            if segs[i] == ".bench" {
                if i + 1 < segs.len() && segs[i + 1] == "ml_files" {
                    return true;
                }
                if i + 3 < segs.len()
                    && segs[i + 1] == "s2n-bignum"
                    && !segs[i + 2].is_empty()
                    && segs[i + 3] == "proofs"
                {
                    return true;
                }
                if i + 2 < segs.len()
                    && segs[i + 1] == "toplevel-thms"
                    && i + 2 == segs.len() - 1
                    && segs[i + 2].ends_with(".ml")
                    && segs[i + 2].len() > 3
                {
                    return true;
                }
            }
            if segs[i] == "research"
                && i + 2 < segs.len()
                && segs[i + 1] == "axis-a"
                && segs[i + 2] == "proof-consultations.jsonl"
                && i + 2 == segs.len() - 1
            {
                return true;
            }
        }
    }
    false
}

pub fn is_protected_write_path(path: &Path, repo_root_opt: Option<&Path>) -> bool {
    let root = repo_root_opt.map(PathBuf::from).unwrap_or_else(repo_root);
    for form in path_forms(path, &root) {
        if form.ends_with(".ots") {
            return true;
        }
        let segs = segments(&form);
        for i in 0..segs.len() {
            if segs[i] == ".git" {
                return true;
            }
            if i + 1 < segs.len()
                && segs[i] == "research"
                && (segs[i + 1] == "axis-a" || segs[i + 1] == "sealed")
            {
                return true;
            }
        }
    }
    false
}

fn check_readable_path(path: &Path) -> EsResult<()> {
    if is_forbidden_path(path, None) {
        return err(
            "forbidden-path",
            format!("refusing protected read path: {}", path.to_string_lossy()),
        );
    }
    Ok(())
}

fn check_writable_path(path: &Path) -> EsResult<()> {
    if is_forbidden_path(path, None) {
        return err(
            "forbidden-path",
            format!("refusing protected write path: {}", path.to_string_lossy()),
        );
    }
    if is_protected_write_path(path, None) {
        return err(
            "protected-path",
            format!(
                "refusing to write protected repository state: {}",
                path.to_string_lossy()
            ),
        );
    }
    Ok(())
}

pub fn display_path(path: &Path, repo_root_opt: Option<&Path>) -> String {
    let root = gov_util::abspath(&repo_root_opt.map(PathBuf::from).unwrap_or_else(repo_root));
    let p = gov_util::abspath(path);
    let rel = gov_util::relpath(&p, &root)
        .to_string_lossy()
        .replace('\\', "/");
    if rel == "." {
        return ".".to_string();
    }
    if rel.starts_with("../") || rel == ".." {
        return p.to_string_lossy().replace('\\', "/");
    }
    rel
}

fn system_mime_types() -> &'static HashMap<String, String> {
    static MAP: OnceLock<HashMap<String, String>> = OnceLock::new();
    MAP.get_or_init(|| {
        let mut map = HashMap::new();
        if let Ok(text) = fs::read_to_string("/etc/mime.types") {
            for line in text.lines() {
                let line = line.split('#').next().unwrap_or("");
                let mut parts = line.split_whitespace();
                let Some(mime) = parts.next() else { continue };
                for ext in parts {
                    map.insert(ext.to_ascii_lowercase(), mime.to_string());
                }
            }
        }
        map
    })
}

pub fn media_type_for(path: &Path) -> String {
    let s = path.to_string_lossy().to_ascii_lowercase();
    if s.ends_with(".jsonl") || s.ends_with(".ndjson") {
        return "application/x-ndjson".to_string();
    }
    if s.ends_with(".json") {
        return "application/json".to_string();
    }
    if s.ends_with(".md") {
        return "text/markdown".to_string();
    }
    if s.ends_with(".txt")
        || s.ends_with(".log")
        || s.ends_with(".out")
        || s.ends_with(".stdout")
        || s.ends_with(".stderr")
    {
        return "text/plain".to_string();
    }
    let ext = Path::new(&s)
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("");
    let guessed: Option<&str> = match ext {
        "bin" => Some("application/octet-stream"),
        "csv" => Some("text/csv"),
        "rs" => Some("application/rls-services+xml"),
        "py" => Some("text/x-python"),
        "sh" => Some("application/x-sh"),
        "pdf" => Some("application/pdf"),
        "tar" => Some("application/x-tar"),
        "zip" => Some("application/zip"),
        "png" => Some("image/png"),
        "jpg" | "jpeg" => Some("image/jpeg"),
        "gif" => Some("image/gif"),
        "html" | "htm" => Some("text/html"),
        "xml" => Some("text/xml"),
        "yaml" | "yml" => Some("application/yaml"),
        "svg" => Some("image/svg+xml"),
        "wasm" => Some("application/wasm"),
        "gz" | "xz" | "ml" => None,
        _ => None,
    };
    if let Some(mime) = guessed {
        return mime.to_string();
    }
    if let Some(mime) = system_mime_types().get(ext) {
        return mime.clone();
    }
    "application/octet-stream".to_string()
}

// ---------------------------------------------------------------------------
// Codecs
// ---------------------------------------------------------------------------

fn run_filter(program: &str, args: &[String], data: &[u8]) -> Result<Vec<u8>, String> {
    let mut child = Command::new(program)
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("{program}: {e}"))?;
    let mut stdin = child
        .stdin
        .take()
        .ok_or_else(|| format!("{program}: stdin unavailable"))?;
    let input = data.to_vec();
    let writer = std::thread::spawn(move || {
        let _ = stdin.write_all(&input);
        let _ = stdin.flush();
    });
    let output = child
        .wait_with_output()
        .map_err(|e| format!("{program}: {e}"))?;
    let _ = writer.join();
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(format!(
            "{program} exited {}: {}",
            output.status.code().unwrap_or(-1),
            stderr.trim()
        ));
    }
    Ok(output.stdout)
}

fn validate_codec_level(codec: &str, level: i64) -> EsResult<()> {
    match codec {
        "zstd" => {
            if !(-131072..=22).contains(&level) {
                return err("bad-level", format!("zstd level out of range: {level}"));
            }
        }
        "xz" => {
            if !(0..=9).contains(&level) {
                return err("bad-level", format!("xz preset out of range: {level}"));
            }
        }
        "gzip" => {
            if !(1..=9).contains(&level) {
                return err("bad-level", format!("gzip level out of range: {level}"));
            }
        }
        "none" => {
            if level != 0 {
                return err("bad-level", "codec 'none' requires level 0");
            }
        }
        _ => return err("unknown-codec", format!("unknown codec: {codec}")),
    }
    Ok(())
}

fn compress_bytes(data: &[u8], codec: &str, level: i64) -> EsResult<Vec<u8>> {
    match codec {
        "none" => Ok(data.to_vec()),
        "gzip" => {
            let args = vec!["-n".to_string(), format!("-{level}"), "-c".to_string()];
            run_filter("gzip", &args, data).map_err(|e| {
                EvidenceStoreError::new("codec-error", format!("gzip compression failed: {e}"))
            })
        }
        "xz" => {
            let args = vec![format!("-{level}"), "-c".to_string()];
            run_filter("xz", &args, data).map_err(|e| {
                EvidenceStoreError::new("codec-error", format!("xz compression failed: {e}"))
            })
        }
        "zstd" => {
            let mut args: Vec<String> = Vec::new();
            if level < 0 {
                args.push(format!("--fast={}", -level));
            } else {
                if level >= 20 {
                    args.push("--ultra".to_string());
                }
                args.push(format!("-{level}"));
            }
            args.push("-q".to_string());
            args.push("-c".to_string());
            run_filter("zstd", &args, data).map_err(|e| {
                EvidenceStoreError::new("codec-error", format!("zstd compression failed: {e}"))
            })
        }
        _ => err("unknown-codec", format!("unknown codec: {codec}")),
    }
}

fn decompress_bytes(data: &[u8], codec: &str) -> EsResult<Vec<u8>> {
    match codec {
        "none" => Ok(data.to_vec()),
        "gzip" => run_filter("gzip", &["-d".into(), "-c".into()], data).map_err(|e| {
            EvidenceStoreError::with_exit("object-corrupt", format!("decompression failed: {e}"), 1)
        }),
        "xz" => run_filter("xz", &["-d".into(), "-c".into()], data).map_err(|e| {
            EvidenceStoreError::with_exit("object-corrupt", format!("decompression failed: {e}"), 1)
        }),
        "zstd" => run_filter("zstd", &["-d".into(), "-q".into(), "-c".into()], data).map_err(|e| {
            EvidenceStoreError::with_exit("object-corrupt", format!("decompression failed: {e}"), 1)
        }),
        _ => err("unknown-codec", format!("unknown codec: {codec}")),
    }
}

// ---------------------------------------------------------------------------
// Gear content-defined chunker
// ---------------------------------------------------------------------------

fn gear_table() -> &'static [u64; 256] {
    static GEAR: OnceLock<[u64; 256]> = OnceLock::new();
    GEAR.get_or_init(|| {
        let mut table = [0u64; 256];
        for i in 0..256usize {
            let mut hasher = Sha256::new();
            hasher.update([i as u8]);
            let digest = hasher.finalize();
            let mut bytes = [0u8; 8];
            bytes.copy_from_slice(&digest[..8]);
            table[i] = u64::from_le_bytes(bytes);
        }
        table
    })
}

pub struct GearChunker {
    min_bytes: usize,
    avg_bits: u32,
    max_bytes: usize,
    mask: u64,
    h: u64,
    buf: Vec<u8>,
    cur_len: usize,
}

impl GearChunker {
    pub fn new(min_bytes: i64, avg_bits: i64, max_bytes: i64) -> EsResult<Self> {
        if min_bytes < 1 || max_bytes < min_bytes || !(1..=31).contains(&avg_bits) {
            return err("bad-chunker", "invalid chunker parameters");
        }
        Ok(GearChunker {
            min_bytes: min_bytes as usize,
            avg_bits: avg_bits as u32,
            max_bytes: max_bytes as usize,
            mask: (1u64 << avg_bits) - 1,
            h: 0,
            buf: Vec::new(),
            cur_len: 0,
        })
    }

    pub fn feed(&mut self, data: &[u8], out: &mut Vec<Vec<u8>>) {
        let gear = gear_table();
        let mask = self.mask;
        let min_bytes = self.min_bytes;
        let max_bytes = self.max_bytes;
        let mut pos = 0usize;
        let n = data.len();
        while pos < n {
            let mut h = self.h;
            let mut cur_len = self.cur_len;
            let remain_cap = max_bytes.saturating_sub(cur_len);
            let limit = n.min(pos.saturating_add(remain_cap));
            let start = pos;
            let mut boundary = false;
            while pos < limit {
                h = h.wrapping_shl(1).wrapping_add(gear[data[pos] as usize]);
                pos += 1;
                cur_len += 1;
                if cur_len >= min_bytes && (h & mask) == 0 {
                    boundary = true;
                    break;
                }
            }
            if pos > start {
                self.buf.extend_from_slice(&data[start..pos]);
            }
            self.h = h;
            self.cur_len = cur_len;
            if cur_len >= max_bytes {
                boundary = true;
            }
            if boundary {
                let chunk = std::mem::take(&mut self.buf);
                self.cur_len = 0;
                self.h = 0;
                out.push(chunk);
            }
        }
    }

    pub fn finish(&mut self) -> Option<Vec<u8>> {
        if self.buf.is_empty() {
            None
        } else {
            let chunk = std::mem::take(&mut self.buf);
            self.cur_len = 0;
            self.h = 0;
            Some(chunk)
        }
    }
}

fn iter_file_chunks(
    path: &Path,
    min_bytes: i64,
    avg_bits: i64,
    max_bytes: i64,
    mut on_chunk: impl FnMut(&[u8]) -> EsResult<()>,
) -> EsResult<()> {
    let mut chunker = GearChunker::new(min_bytes, avg_bits, max_bytes)?;
    let mut file = File::open(path).map_err(|e| {
        EvidenceStoreError::new(
            "missing-input",
            format!("cannot open {}: {e}", path.to_string_lossy()),
        )
    })?;
    let mut block = vec![0u8; 1 << 20];
    loop {
        let read = file.read(&mut block).map_err(|e| {
            EvidenceStoreError::new(
                "io-error",
                format!("cannot read {}: {e}", path.to_string_lossy()),
            )
        })?;
        if read == 0 {
            break;
        }
        let mut chunks: Vec<Vec<u8>> = Vec::new();
        chunker.feed(&block[..read], &mut chunks);
        for chunk in chunks {
            on_chunk(&chunk)?;
        }
    }
    if let Some(tail) = chunker.finish() {
        on_chunk(&tail)?;
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Manifest model and validation
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
pub struct Settings {
    pub codec: String,
    pub level: i64,
    pub chunk_min: i64,
    pub chunk_avg_bits: i64,
    pub chunk_max: i64,
}

impl Settings {
    fn to_value(&self) -> PValue {
        PValue::obj(vec![
            ("codec", PValue::Str(self.codec.clone())),
            ("level", PValue::Int(self.level)),
            (
                "chunker",
                PValue::obj(vec![
                    ("algorithm", PValue::Str("gear64-cdc".to_string())),
                    ("min_bytes", PValue::Int(self.chunk_min)),
                    ("avg_bits", PValue::Int(self.chunk_avg_bits)),
                    ("max_bytes", PValue::Int(self.chunk_max)),
                ]),
            ),
        ])
    }
}

#[derive(Debug, Clone)]
pub struct Entry {
    pub id: String,
    pub sha256: String,
    pub size: i64,
    pub media_type: String,
    pub workload: Option<String>,
    pub kind: Option<String>,
    pub chunks: Vec<String>,
    pub chunk_sizes: Vec<i64>,
    pub source_path: String,
    pub source_sha256: String,
    pub source_size: i64,
    pub references: Vec<String>,
}

impl Entry {
    fn to_value(&self) -> PValue {
        PValue::obj(vec![
            ("id", PValue::Str(self.id.clone())),
            ("sha256", PValue::Str(self.sha256.clone())),
            ("size", PValue::Int(self.size)),
            ("media_type", PValue::Str(self.media_type.clone())),
            (
                "workload",
                self.workload
                    .clone()
                    .map(PValue::Str)
                    .unwrap_or(PValue::Null),
            ),
            (
                "kind",
                self.kind.clone().map(PValue::Str).unwrap_or(PValue::Null),
            ),
            (
                "chunks",
                PValue::Arr(self.chunks.iter().cloned().map(PValue::Str).collect()),
            ),
            (
                "chunk_sizes",
                PValue::Arr(self.chunk_sizes.iter().map(|n| PValue::Int(*n)).collect()),
            ),
            (
                "provenance",
                PValue::obj(vec![
                    ("source_path", PValue::Str(self.source_path.clone())),
                    ("source_sha256", PValue::Str(self.source_sha256.clone())),
                    ("source_size", PValue::Int(self.source_size)),
                    (
                        "references",
                        PValue::Arr(self.references.iter().cloned().map(PValue::Str).collect()),
                    ),
                ]),
            ),
        ])
    }

    fn from_value(value: &PValue) -> Result<Entry, String> {
        let id = value.get_str("id").ok_or("missing id")?.to_string();
        let sha256 = value.get_str("sha256").ok_or("missing sha256")?.to_string();
        let size = value.get_i64("size").ok_or("missing size")?;
        let media_type = value
            .get_str("media_type")
            .ok_or("missing media_type")?
            .to_string();
        let workload = value
            .get("workload")
            .and_then(PValue::as_str)
            .map(str::to_string);
        let kind = value
            .get("kind")
            .and_then(PValue::as_str)
            .map(str::to_string);
        let chunks = value
            .get("chunks")
            .and_then(PValue::as_arr)
            .ok_or("missing chunks")?
            .iter()
            .map(|v| v.as_str().map(str::to_string).ok_or("bad chunk"))
            .collect::<Result<Vec<_>, _>>()?;
        let chunk_sizes = value
            .get("chunk_sizes")
            .and_then(PValue::as_arr)
            .ok_or("missing chunk_sizes")?
            .iter()
            .map(|v| v.as_i64().ok_or("bad chunk size"))
            .collect::<Result<Vec<_>, _>>()?;
        let prov = value.get("provenance").ok_or("missing provenance")?;
        let source_path = prov
            .get_str("source_path")
            .ok_or("missing source_path")?
            .to_string();
        let source_sha256 = prov
            .get_str("source_sha256")
            .ok_or("missing source_sha256")?
            .to_string();
        let source_size = prov.get_i64("source_size").ok_or("missing source_size")?;
        let references = prov
            .get("references")
            .and_then(PValue::as_arr)
            .ok_or("missing references")?
            .iter()
            .map(|v| v.as_str().map(str::to_string).ok_or("bad ref"))
            .collect::<Result<Vec<_>, _>>()?;
        Ok(Entry {
            id,
            sha256,
            size,
            media_type,
            workload,
            kind,
            chunks,
            chunk_sizes,
            source_path,
            source_sha256,
            source_size,
            references,
        })
    }
}

#[derive(Debug, Clone)]
pub struct Manifest {
    pub settings: Settings,
    pub entries: Vec<Entry>,
    pub raw_value: PValue,
}

fn is_hex64_lower(text: &str) -> bool {
    text.len() == 64 && text.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

fn is_int_value(v: &PValue) -> bool {
    matches!(v, PValue::Int(_) | PValue::UInt(_))
}

fn int_value(v: &PValue) -> Option<i64> {
    match v {
        PValue::Int(i) => Some(*i),
        PValue::UInt(u) => i64::try_from(*u).ok(),
        _ => None,
    }
}

fn pvalue_repr(value: Option<&PValue>) -> String {
    match value {
        None | Some(PValue::Null) => "None".to_string(),
        Some(PValue::Bool(b)) => if *b { "True" } else { "False" }.to_string(),
        Some(PValue::Int(i)) => i.to_string(),
        Some(PValue::UInt(u)) => u.to_string(),
        Some(PValue::Float(f)) => measurement_util::py_float_repr(*f),
        Some(PValue::Str(s)) => gov_util::py_repr(s),
        Some(other) => other.dumps_compact(true, true),
    }
}

pub fn validate_manifest_structure(manifest: &PValue) -> Vec<String> {
    let mut errors: Vec<String> = Vec::new();
    let Some(_) = manifest.as_obj() else {
        return vec!["manifest must be a JSON object".to_string()];
    };
    if manifest.get("schema").and_then(PValue::as_str) != Some(SCHEMA) {
        errors.push(format!(
            "unexpected schema: {}",
            pvalue_repr(manifest.get("schema"))
        ));
    }
    let settings = manifest.get("settings");
    if !settings.map(|s| s.as_obj().is_some()).unwrap_or(false) {
        errors.push("missing settings object".to_string());
    } else if let Some(settings) = settings {
        let codec_v = settings.get("codec");
        let level_v = settings.get("level");
        let codec = codec_v.and_then(PValue::as_str);
        if codec.is_none() || default_level(codec.unwrap_or("")).is_none() {
            errors.push(format!("bad settings codec: {}", pvalue_repr(codec_v)));
        }
        if !level_v.map(is_int_value).unwrap_or(false) {
            errors.push("settings level must be an integer".to_string());
        } else if let (Some(c), Some(lv)) = (codec, level_v.and_then(int_value)) {
            if default_level(c).is_some() {
                if let Err(e) = validate_codec_level(c, lv) {
                    errors.push(format!("{}: {}", e.code, e.message));
                }
            }
        }
        let chunker = settings.get("chunker");
        if !chunker.map(|c| c.as_obj().is_some()).unwrap_or(false) {
            errors.push("missing settings.chunker".to_string());
        } else if let Some(chunker) = chunker {
            if chunker.get("algorithm").and_then(PValue::as_str) != Some("gear64-cdc") {
                errors.push(format!(
                    "bad chunker algorithm: {}",
                    pvalue_repr(chunker.get("algorithm"))
                ));
            }
            for name in ["min_bytes", "avg_bits", "max_bytes"] {
                if !chunker.get(name).map(is_int_value).unwrap_or(false) {
                    errors.push(format!("chunker.{name} must be an integer"));
                }
            }
            let all_ints = ["min_bytes", "avg_bits", "max_bytes"]
                .iter()
                .all(|k| chunker.get(k).map(is_int_value).unwrap_or(false));
            if all_ints {
                let min_b = chunker.get("min_bytes").and_then(int_value).unwrap_or(0);
                let avg_b = chunker.get("avg_bits").and_then(int_value).unwrap_or(0);
                let max_b = chunker.get("max_bytes").and_then(int_value).unwrap_or(0);
                if min_b < 1 || max_b < min_b || !(1..=31).contains(&avg_b) {
                    errors.push("invalid chunker bounds".to_string());
                }
            }
        }
    }
    let Some(entries) = manifest.get("entries").and_then(PValue::as_arr) else {
        errors.push("entries must be a list".to_string());
        return errors;
    };
    let mut seen_ids: HashSet<String> = HashSet::new();
    for (i, entry) in entries.iter().enumerate() {
        let prefix = format!("entries[{i}]");
        if entry.as_obj().is_none() {
            errors.push(format!("{prefix} must be an object"));
            continue;
        }
        let eid = entry.get("id");
        match eid.and_then(PValue::as_str) {
            None => errors.push(format!("{prefix}.id must be a non-empty string")),
            Some("") => errors.push(format!("{prefix}.id must be a non-empty string")),
            Some(id) => {
                if !seen_ids.insert(id.to_string()) {
                    errors.push(format!("{prefix}.id duplicate: {id}"));
                }
            }
        }
        let digest_val = entry.get("sha256");
        let digest = digest_val.and_then(PValue::as_str);
        if digest.map(is_hex64_lower) != Some(true) {
            errors.push(format!("{prefix}.sha256 must be lowercase sha256 hex"));
        }
        let size_val = entry.get("size");
        let valid_size = size_val
            .and_then(int_value)
            .filter(|v| *v >= 0 && size_val.map(is_int_value).unwrap_or(false));
        if valid_size.is_none() {
            errors.push(format!("{prefix}.size must be a non-negative integer"));
        }
        if entry
            .get("media_type")
            .and_then(PValue::as_str)
            .map(|s| !s.is_empty())
            != Some(true)
        {
            errors.push(format!("{prefix}.media_type must be a non-empty string"));
        }
        for label in ["workload", "kind"] {
            if let Some(v) = entry.get(label) {
                if !matches!(v, PValue::Null | PValue::Str(_)) {
                    errors.push(format!("{prefix}.{label} must be a string or null"));
                }
            }
        }
        let chunks_val = entry.get("chunks");
        let chunks: Option<Vec<String>> = chunks_val.and_then(PValue::as_arr).and_then(|arr| {
            let mut out = Vec::new();
            for item in arr {
                match item.as_str() {
                    Some(s) if is_hex64_lower(s) => out.push(s.to_string()),
                    _ => return None,
                }
            }
            Some(out)
        });
        if chunks.is_none() {
            errors.push(format!(
                "{prefix}.chunks must be a list of sha256 hex strings"
            ));
        }
        let sizes_val = entry.get("chunk_sizes");
        let sizes: Option<Vec<i64>> = sizes_val.and_then(PValue::as_arr).and_then(|arr| {
            let mut out = Vec::new();
            for item in arr {
                if !is_int_value(item) {
                    return None;
                }
                let v = int_value(item)?;
                if v <= 0 {
                    return None;
                }
                out.push(v);
            }
            Some(out)
        });
        if sizes.is_none() {
            errors.push(format!(
                "{prefix}.chunk_sizes must be a list of positive integers"
            ));
        }
        if let (Some(chunks), Some(sizes)) = (&chunks, &sizes) {
            if chunks.len() != sizes.len() {
                errors.push(format!("{prefix}.chunks and chunk_sizes length mismatch"));
            } else if let Some(size) = size_val.filter(|v| is_int_value(v)).and_then(int_value) {
                let sum: i64 = sizes.iter().sum();
                if sum != size {
                    errors.push(format!("{prefix}.chunk_sizes sum {sum} != size {size}"));
                }
                if size == 0 && !chunks.is_empty() {
                    errors.push(format!("{prefix} has chunks for an empty file"));
                }
                if size > 0 && chunks.is_empty() {
                    errors.push(format!("{prefix} has no chunks for a non-empty file"));
                }
            }
        }
        let prov = entry.get("provenance");
        if !prov.map(|p| p.as_obj().is_some()).unwrap_or(false) {
            errors.push(format!("{prefix}.provenance must be an object"));
        } else if let Some(prov) = prov {
            if prov
                .get("source_path")
                .and_then(PValue::as_str)
                .map(|s| !s.is_empty())
                != Some(true)
            {
                errors.push(format!(
                    "{prefix}.provenance.source_path must be a non-empty string"
                ));
            }
            let source_sha = prov.get("source_sha256").and_then(PValue::as_str);
            if source_sha != digest {
                errors.push(format!(
                    "{prefix}.provenance.source_sha256 does not match sha256"
                ));
            }
            let source_size = prov.get("source_size").and_then(int_value);
            let entry_size = size_val.and_then(int_value);
            if source_size != entry_size {
                errors.push(format!(
                    "{prefix}.provenance.source_size does not match size"
                ));
            }
            let refs_ok = prov
                .get("references")
                .and_then(PValue::as_arr)
                .map(|arr| arr.iter().all(|r| r.as_str().is_some()))
                .unwrap_or(false);
            if !refs_ok {
                errors.push(format!(
                    "{prefix}.provenance.references must be a list of strings"
                ));
            }
        }
    }
    errors
}

fn manifest_from_value(value: &PValue) -> Result<Manifest, String> {
    let settings_v = value.get("settings").ok_or("missing settings")?;
    let settings = Settings {
        codec: settings_v.get_str("codec").ok_or("bad codec")?.to_string(),
        level: settings_v.get_i64("level").ok_or("bad level")?,
        chunk_min: settings_v
            .get("chunker")
            .and_then(|c| c.get_i64("min_bytes"))
            .ok_or("bad chunk min")?,
        chunk_avg_bits: settings_v
            .get("chunker")
            .and_then(|c| c.get_i64("avg_bits"))
            .ok_or("bad avg bits")?,
        chunk_max: settings_v
            .get("chunker")
            .and_then(|c| c.get_i64("max_bytes"))
            .ok_or("bad chunk max")?,
    };
    let entries = value
        .get("entries")
        .and_then(PValue::as_arr)
        .ok_or("missing entries")?
        .iter()
        .map(Entry::from_value)
        .collect::<Result<Vec<_>, _>>()?;
    Ok(Manifest {
        settings,
        entries,
        raw_value: value.clone(),
    })
}

pub fn load_manifest(store: &Path, require: bool) -> EsResult<Option<(Manifest, Vec<u8>)>> {
    let path = store.join("manifest.json");
    let path_s = py_path_string(&path);
    if !path.is_file() {
        if require {
            return err("missing-manifest", format!("no manifest at {path_s}"));
        }
        return Ok(None);
    }
    let raw = fs::read(&path).map_err(|e| {
        EvidenceStoreError::with_exit("bad-manifest", format!("cannot parse {path_s}: {e}"), 1)
    })?;
    let text = String::from_utf8(raw.clone()).map_err(|e| {
        EvidenceStoreError::with_exit("bad-manifest", format!("cannot parse {path_s}: {e}"), 1)
    })?;
    let value = measurement_util::read_json_str_py_loose(&text).map_err(|e| {
        EvidenceStoreError::with_exit("bad-manifest", format!("cannot parse {path_s}: {e}"), 1)
    })?;
    let errors = validate_manifest_structure(&value);
    if !errors.is_empty() {
        let shown = errors.into_iter().take(5).collect::<Vec<_>>().join("; ");
        return err_exit(
            "bad-manifest",
            format!("{path_s} failed validation: {shown}"),
            1,
        );
    }
    let manifest = manifest_from_value(&value).map_err(|e| {
        EvidenceStoreError::with_exit(
            "bad-manifest",
            format!("{path_s} failed validation: {e}"),
            1,
        )
    })?;
    Ok(Some((manifest, raw)))
}

pub fn manifest_to_bytes(manifest: &PValue) -> Vec<u8> {
    let mut text = manifest.dumps_canonical(false);
    text.push('\n');
    text.into_bytes()
}

fn digest_hex(digest: &[u8]) -> String {
    let mut out = String::with_capacity(digest.len() * 2);
    for byte in digest {
        out.push(char::from_digit((byte >> 4) as u32, 16).unwrap_or('0'));
        out.push(char::from_digit((byte & 0xf) as u32, 16).unwrap_or('0'));
    }
    out
}

fn sha256_file_bytes(path: &Path) -> EsResult<String> {
    sha256::hex_file(path)
        .map_err(|e| EvidenceStoreError::with_exit("missing-input", format!("cannot read {e}"), 2))
}

pub fn object_path(store: &Path, digest: &str, codec: &str) -> PathBuf {
    store
        .join("objects")
        .join("sha256")
        .join(&digest[..2])
        .join(format!("{digest}.{codec}"))
}

fn temp_path_near(target: &Path) -> PathBuf {
    let parent = target.parent().unwrap_or_else(|| Path::new("."));
    let name = target.file_name().and_then(|n| n.to_str()).unwrap_or("tmp");
    let n = TEMP_COUNTER.fetch_add(1, Ordering::SeqCst);
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    parent.join(format!(".{name}.{}.{n}.{nanos}.tmp", std::process::id()))
}

fn create_temp_file_near(target: &Path) -> EsResult<(PathBuf, File)> {
    let parent = target.parent().unwrap_or_else(|| Path::new("."));
    fs::create_dir_all(parent).map_err(|e| {
        EvidenceStoreError::new(
            "io-error",
            format!("cannot create {}: {e}", parent.display()),
        )
    })?;
    for _ in 0..8 {
        let tmp = temp_path_near(target);
        match OpenOptions::new().write(true).create_new(true).open(&tmp) {
            Ok(file) => return Ok((tmp, file)),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => {
                return err(
                    "io-error",
                    format!("cannot create temp near {}: {e}", target.display()),
                )
            }
        }
    }
    err(
        "io-error",
        format!("cannot allocate temp file near {}", target.display()),
    )
}

fn atomic_write_bytes(target: &Path, data: &[u8], max_bytes: usize, replace: bool) -> EsResult<()> {
    if data.len() > max_bytes {
        return err(
            "file-too-large",
            format!(
                "{} would be {} bytes, over limit {}",
                py_path_string(target),
                data.len(),
                max_bytes
            ),
        );
    }
    let (tmp, mut file) = create_temp_file_near(target)?;
    let result: EsResult<()> = (|| {
        file.write_all(data)
            .map_err(|e| EvidenceStoreError::new("io-error", format!("write: {e}")))?;
        file.flush()
            .map_err(|e| EvidenceStoreError::new("io-error", format!("flush: {e}")))?;
        file.sync_all()
            .map_err(|e| EvidenceStoreError::new("io-error", format!("fsync: {e}")))?;
        drop(file);
        if !replace && target.exists() {
            return err(
                "object-conflict",
                format!("refusing to replace {}", py_path_string(target)),
            );
        }
        fs::rename(&tmp, target).map_err(|e| {
            EvidenceStoreError::new(
                "io-error",
                format!("cannot replace {}: {e}", py_path_string(target)),
            )
        })?;
        Ok(())
    })();
    if result.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    result
}

// ---------------------------------------------------------------------------
// Settings, entry resolution and pack
// ---------------------------------------------------------------------------

fn default_settings(codec: Option<&str>, level: Option<i64>) -> EsResult<Settings> {
    let codec = codec.unwrap_or(DEFAULT_CODEC).to_string();
    let Some(def) = default_level(&codec) else {
        return err("unknown-codec", format!("unknown codec: {codec}"));
    };
    let lv = level.unwrap_or(def);
    validate_codec_level(&codec, lv)?;
    Ok(Settings {
        codec,
        level: lv,
        chunk_min: DEFAULT_CHUNK_MIN,
        chunk_avg_bits: DEFAULT_CHUNK_AVG_BITS,
        chunk_max: DEFAULT_CHUNK_MAX,
    })
}

fn resolve_settings(
    existing: Option<&Manifest>,
    codec: Option<&str>,
    level: Option<i64>,
    chunk_min: Option<i64>,
    chunk_avg_bits: Option<i64>,
    chunk_max: Option<i64>,
) -> EsResult<Settings> {
    if let Some(manifest) = existing {
        let old = &manifest.settings;
        let checks: [(&str, Option<i64>, i64); 4] = [
            ("level", level, old.level),
            ("chunker.min_bytes", chunk_min, old.chunk_min),
            ("chunker.avg_bits", chunk_avg_bits, old.chunk_avg_bits),
            ("chunker.max_bytes", chunk_max, old.chunk_max),
        ];
        if let Some(new_codec) = codec {
            if new_codec != old.codec {
                return err(
                    "settings-mismatch",
                    format!(
                        "store uses codec={}; requested {}",
                        gov_util::py_repr(&old.codec),
                        gov_util::py_repr(new_codec)
                    ),
                );
            }
        }
        for (name, new, cur) in checks {
            if let Some(new) = new {
                if new != cur {
                    return err(
                        "settings-mismatch",
                        format!("store uses {name}={cur}; requested {new}"),
                    );
                }
            }
        }
        return Ok(old.clone());
    }
    let mut settings = default_settings(codec, level)?;
    if let Some(v) = chunk_min {
        settings.chunk_min = v;
    }
    if let Some(v) = chunk_avg_bits {
        settings.chunk_avg_bits = v;
    }
    if let Some(v) = chunk_max {
        settings.chunk_max = v;
    }
    if settings.chunk_min < 1
        || settings.chunk_max < settings.chunk_min
        || !(1..=31).contains(&settings.chunk_avg_bits)
    {
        return err("bad-chunker", "invalid chunker parameters");
    }
    Ok(settings)
}

fn resolve_entry<'a>(
    manifest: &'a Manifest,
    entry_id: Option<&str>,
    sha256: Option<&str>,
    path: Option<&str>,
) -> EsResult<&'a Entry> {
    if let Some(id) = entry_id {
        return manifest.entries.iter().find(|e| e.id == id).ok_or_else(|| {
            EvidenceStoreError::with_exit(
                "not-found",
                format!("no entry with id {}", gov_util::py_repr(id)),
                1,
            )
        });
    }
    let matches: Vec<&Entry> = if let Some(digest) = sha256 {
        if !is_hex64_lower(digest) {
            return err("bad-digest", "sha256 must be 64 lowercase hex characters");
        }
        manifest
            .entries
            .iter()
            .filter(|e| e.sha256 == digest)
            .collect()
    } else if let Some(raw_path) = path {
        let target = display_path(Path::new(raw_path), None);
        manifest
            .entries
            .iter()
            .filter(|e| e.source_path == target || e.id == raw_path)
            .collect()
    } else {
        return err("bad-query", "one of --id, --sha256 or --path is required");
    };
    if matches.is_empty() {
        return err_exit("not-found", "no matching entry", 1);
    }
    if matches.len() > 1 {
        return err("ambiguous-entry", "multiple entries match; use --id");
    }
    Ok(matches[0])
}

pub fn pack_paths(
    store: &Path,
    paths: &[String],
    ids: Option<&[String]>,
    workload: Option<&str>,
    kind: Option<&str>,
    refs: &[String],
    codec: Option<&str>,
    level: Option<i64>,
    chunk_min: Option<i64>,
    chunk_avg_bits: Option<i64>,
    chunk_max: Option<i64>,
    max_input_bytes: i64,
    max_store_file_bytes: usize,
) -> EsResult<PValue> {
    let store_s = py_path_string(store);
    check_writable_path(store)?;
    check_writable_path(&store.join("manifest.json"))?;
    if store.exists() && !store.is_dir() {
        return err(
            "bad-store",
            format!("store path is not a directory: {store_s}"),
        );
    }
    let (manifest_opt, raw_before) = {
        let loaded = load_manifest(store, false)?;
        match loaded {
            Some((m, raw)) => (Some(m), Some(raw)),
            None => (None, None),
        }
    };
    let existing_manifest_sha = raw_before.as_ref().map(|b| sha256::hex(b));
    let settings = resolve_settings(
        manifest_opt.as_ref(),
        codec,
        level,
        chunk_min,
        chunk_avg_bits,
        chunk_max,
    )?;
    if paths.is_empty() {
        return err("bad-input", "pack requires at least one path");
    }
    if let Some(ids) = ids {
        if ids.len() != paths.len() {
            return err("bad-input", "--id count must match path count");
        }
        if paths.len() > 1 {
            return err("bad-input", "--id is only supported with a single path");
        }
        if ids.iter().any(|id| id.is_empty()) {
            return err("bad-input", "entry id must be a non-empty string");
        }
    }
    struct Preflight {
        raw_path: String,
        id: String,
    }
    let mut preflight: Vec<Preflight> = Vec::new();
    let mut batch_ids: HashSet<String> = HashSet::new();
    for raw_path in paths {
        check_readable_path(Path::new(raw_path))?;
        let p = Path::new(raw_path);
        let meta = fs::symlink_metadata(p).map_err(|e| {
            EvidenceStoreError::new("missing-input", format!("cannot stat {raw_path}: {e}"))
        })?;
        if meta.file_type().is_symlink() {
            return err(
                "symlink-refused",
                format!("refusing symlink input: {raw_path}"),
            );
        }
        if !meta.file_type().is_file() {
            return err(
                "not-a-file",
                format!("input is not a regular file: {raw_path}"),
            );
        }
        if meta.len() as i64 > max_input_bytes {
            return err(
                "oversized-input",
                format!(
                    "{raw_path} is {} bytes, over max_input_bytes {max_input_bytes}",
                    meta.len()
                ),
            );
        }
        let entry_id = match ids {
            Some(ids) => ids[0].clone(),
            None => display_path(p, None),
        };
        if !batch_ids.insert(entry_id.clone()) {
            return err("id-conflict", format!("duplicate id in batch: {entry_id}"));
        }
        preflight.push(Preflight {
            raw_path: raw_path.clone(),
            id: entry_id,
        });
    }
    let refs_sorted: Vec<String> = refs
        .iter()
        .cloned()
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect();
    let mut new_entries: Vec<PValue> = manifest_opt
        .as_ref()
        .map(|m| m.entries.iter().map(Entry::to_value).collect())
        .unwrap_or_default();
    let mut object_cache: HashSet<String> = HashSet::new();
    let mut created_objects: Vec<PathBuf> = Vec::new();
    let mut results: Vec<PValue> = Vec::new();
    let mut changed = false;

    let inner: EsResult<PValue> = (|| {
        for item in &preflight {
            let raw_path = item.raw_path.as_str();
            let entry_id = item.id.as_str();
            check_readable_path(Path::new(raw_path))?;
            let p = Path::new(raw_path);
            let file = File::open(p).map_err(|e| {
                EvidenceStoreError::new("missing-input", format!("cannot open {raw_path}: {e}"))
            })?;
            let meta_before = file.metadata().map_err(|e| {
                EvidenceStoreError::new("missing-input", format!("cannot stat {raw_path}: {e}"))
            })?;
            let mut whole = Sha256::new();
            let mut total: i64 = 0;
            let mut chunk_digests: Vec<String> = Vec::new();
            let mut chunk_sizes: Vec<i64> = Vec::new();
            let mut chunker = GearChunker::new(
                settings.chunk_min,
                settings.chunk_avg_bits,
                settings.chunk_max,
            )?;
            let mut block = vec![0u8; 1 << 20];
            let mut file_reader = file;
            let mut all_chunks: Vec<Vec<u8>> = Vec::new();
            loop {
                let read = file_reader.read(&mut block).map_err(|e| {
                    EvidenceStoreError::new("io-error", format!("cannot read {raw_path}: {e}"))
                })?;
                if read == 0 {
                    break;
                }
                chunker.feed(&block[..read], &mut all_chunks);
                for chunk in all_chunks.drain(..) {
                    process_pack_chunk(
                        &chunk,
                        store,
                        &settings,
                        max_store_file_bytes,
                        &mut whole,
                        &mut total,
                        &mut chunk_digests,
                        &mut chunk_sizes,
                        &mut object_cache,
                        &mut created_objects,
                    )?;
                }
            }
            if let Some(tail) = chunker.finish() {
                process_pack_chunk(
                    &tail,
                    store,
                    &settings,
                    max_store_file_bytes,
                    &mut whole,
                    &mut total,
                    &mut chunk_digests,
                    &mut chunk_sizes,
                    &mut object_cache,
                    &mut created_objects,
                )?;
            }
            let meta_after = file_reader.metadata().map_err(|e| {
                EvidenceStoreError::new("missing-input", format!("cannot stat {raw_path}: {e}"))
            })?;
            if meta_before.len() != meta_after.len()
                || meta_before.modified().ok() != meta_after.modified().ok()
            {
                return err(
                    "source-changed",
                    format!("input changed while reading: {raw_path}"),
                );
            }
            if total != meta_after.len() as i64 {
                return err(
                    "source-changed",
                    format!(
                        "read {total} bytes from {raw_path} but stat size is {}",
                        meta_after.len()
                    ),
                );
            }
            let sha = digest_hex(&whole.finalize());
            let entry = Entry {
                id: entry_id.to_string(),
                sha256: sha.clone(),
                size: total,
                media_type: media_type_for(p),
                workload: workload.map(str::to_string),
                kind: kind.map(str::to_string),
                chunks: chunk_digests.clone(),
                chunk_sizes: chunk_sizes.clone(),
                source_path: display_path(p, None),
                source_sha256: sha.clone(),
                source_size: total,
                references: refs_sorted.clone(),
            };
            let entry_value = entry.to_value();
            if let Some(pos) = new_entries
                .iter()
                .position(|e| e.get_str("id") == Some(entry_id))
            {
                if new_entries[pos] == entry_value {
                    results.push(PValue::obj(vec![
                        ("id", PValue::Str(entry_id.to_string())),
                        ("status", PValue::Str("present".to_string())),
                        ("bytes", PValue::Int(total)),
                        ("chunks", PValue::Int(chunk_digests.len() as i64)),
                        ("sha256", PValue::Str(sha)),
                    ]));
                    continue;
                }
                return err(
                    "id-conflict",
                    format!(
                        "entry id {} already exists with different content/metadata",
                        gov_util::py_repr(entry_id)
                    ),
                );
            }
            new_entries.push(entry_value);
            changed = true;
            results.push(PValue::obj(vec![
                ("id", PValue::Str(entry_id.to_string())),
                ("status", PValue::Str("packed".to_string())),
                ("bytes", PValue::Int(total)),
                ("chunks", PValue::Int(chunk_digests.len() as i64)),
                ("sha256", PValue::Str(sha)),
            ]));
        }
        new_entries.sort_by(|a, b| {
            a.get_str("id")
                .unwrap_or("")
                .cmp(b.get_str("id").unwrap_or(""))
        });
        let new_manifest_value = PValue::obj(vec![
            ("schema", PValue::Str(SCHEMA.to_string())),
            ("settings", settings.to_value()),
            ("entries", PValue::Arr(new_entries.clone())),
        ]);
        let errors = validate_manifest_structure(&new_manifest_value);
        if !errors.is_empty() {
            let shown = errors.into_iter().take(5).collect::<Vec<_>>().join("; ");
            return err(
                "bad-manifest",
                format!("constructed manifest invalid: {shown}"),
            );
        }
        let mut manifest_blob = manifest_to_bytes(&new_manifest_value);
        if manifest_blob.len() > max_store_file_bytes {
            return err(
                "manifest-too-large",
                format!(
                    "manifest would be {} bytes, over limit {max_store_file_bytes}",
                    manifest_blob.len()
                ),
            );
        }
        if changed || manifest_opt.is_none() {
            check_writable_path(&store.join("manifest.json"))?;
            atomic_write_bytes(
                &store.join("manifest.json"),
                &manifest_blob,
                max_store_file_bytes,
                true,
            )?;
        } else if let Some(raw) = &raw_before {
            manifest_blob = raw.clone();
        }
        let manifest_sha = sha256::hex(&manifest_blob);
        Ok(PValue::obj(vec![
            ("status", PValue::Str("ok".to_string())),
            ("store", PValue::Str(store_s.clone())),
            ("entries_changed", PValue::Bool(changed)),
            ("results", PValue::Arr(results.clone())),
            ("manifest_sha256", PValue::Str(manifest_sha)),
            ("manifest_bytes", PValue::Int(manifest_blob.len() as i64)),
            ("entries", PValue::Int(new_entries.len() as i64)),
            (
                "manifest_changed",
                PValue::Bool(changed || manifest_opt.is_none()),
            ),
            (
                "previous_manifest_sha256",
                existing_manifest_sha
                    .clone()
                    .map(PValue::Str)
                    .unwrap_or(PValue::Null),
            ),
        ]))
    })();
    match inner {
        Ok(value) => Ok(value),
        Err(e) => {
            for obj in &created_objects {
                let _ = fs::remove_file(obj);
                if let Some(parent) = obj.parent() {
                    if parent.is_dir() {
                        let empty = fs::read_dir(parent)
                            .map(|mut it| it.next().is_none())
                            .unwrap_or(false);
                        if empty {
                            let _ = fs::remove_dir(parent);
                        }
                    }
                }
            }
            Err(e)
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn process_pack_chunk(
    chunk: &[u8],
    store: &Path,
    settings: &Settings,
    max_store_file_bytes: usize,
    whole: &mut Sha256,
    total: &mut i64,
    chunk_digests: &mut Vec<String>,
    chunk_sizes: &mut Vec<i64>,
    object_cache: &mut HashSet<String>,
    created_objects: &mut Vec<PathBuf>,
) -> EsResult<()> {
    whole.update(chunk);
    *total += chunk.len() as i64;
    let digest = sha256::hex(chunk);
    chunk_digests.push(digest.clone());
    chunk_sizes.push(chunk.len() as i64);
    let obj = object_path(store, &digest, &settings.codec);
    if obj.exists() {
        if !object_cache.contains(&digest) {
            let stored = fs::read(&obj).map_err(|e| {
                EvidenceStoreError::with_exit(
                    "object-corrupt",
                    format!("cannot read {}: {e}", py_path_string(&obj)),
                    1,
                )
            })?;
            let raw = decompress_bytes(&stored, &settings.codec)?;
            if sha256::hex(&raw) != digest || raw.len() != chunk.len() {
                return err_exit(
                    "object-corrupt",
                    format!("existing object {digest} does not match its content address"),
                    1,
                );
            }
            object_cache.insert(digest);
        }
    } else {
        let compressed = compress_bytes(chunk, &settings.codec, settings.level)?;
        if compressed.len() > max_store_file_bytes {
            return err(
                "object-too-large",
                format!(
                    "compressed object {digest} is {} bytes, over limit {max_store_file_bytes}",
                    compressed.len()
                ),
            );
        }
        check_writable_path(&obj)?;
        atomic_write_bytes(&obj, &compressed, max_store_file_bytes, false)?;
        created_objects.push(obj);
        object_cache.insert(digest);
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Verified reads, get, verify and stats
// ---------------------------------------------------------------------------

fn iter_verified_chunks(
    store: &Path,
    manifest: &Manifest,
    entry: &Entry,
    mut on_chunk: impl FnMut(&[u8]) -> EsResult<()>,
) -> EsResult<()> {
    let codec = &manifest.settings.codec;
    for (i, digest) in entry.chunks.iter().enumerate() {
        let obj = object_path(store, digest, codec);
        if !obj.is_file() {
            return err_exit(
                "missing-object",
                format!("entry {}: missing object {digest}", entry.id),
                1,
            );
        }
        let stored = fs::read(&obj).map_err(|e| {
            EvidenceStoreError::with_exit(
                "missing-object",
                format!("cannot read {}: {e}", py_path_string(&obj)),
                1,
            )
        })?;
        let raw = decompress_bytes(&stored, codec)?;
        if sha256::hex(&raw) != *digest {
            return err_exit(
                "object-corrupt",
                format!("entry {}: object {digest} failed content digest", entry.id),
                1,
            );
        }
        let expected = entry.chunk_sizes[i];
        if raw.len() as i64 != expected {
            return err_exit(
                "object-corrupt",
                format!(
                    "entry {}: object {digest} has {} bytes, expected {expected}",
                    entry.id,
                    raw.len()
                ),
                1,
            );
        }
        on_chunk(&raw)?;
    }
    Ok(())
}

pub fn get_entry(
    store: &Path,
    out_path: &str,
    entry_id: Option<&str>,
    sha256_req: Option<&str>,
    path: Option<&str>,
    force: bool,
    allow_large_output: bool,
    max_output_bytes: usize,
) -> EsResult<PValue> {
    let (manifest, _raw) = load_manifest(store, true)?.expect("required manifest");
    let entry = resolve_entry(&manifest, entry_id, sha256_req, path)?.clone();
    if out_path == "-" {
        let mut hasher = Sha256::new();
        let mut size: i64 = 0;
        let stdout = std::io::stdout();
        let mut lock = stdout.lock();
        iter_verified_chunks(store, &manifest, &entry, |chunk| {
            lock.write_all(chunk).map_err(|e| {
                EvidenceStoreError::with_exit("io-error", format!("write stdout: {e}"), 1)
            })?;
            hasher.update(chunk);
            size += chunk.len() as i64;
            Ok(())
        })?;
        let _ = lock.flush();
        let digest = digest_hex(&hasher.finalize());
        if size != entry.size || digest != entry.sha256 {
            return err_exit(
                "integrity-failure",
                format!("entry {}: restored bytes do not match manifest", entry.id),
                1,
            );
        }
        return Ok(PValue::obj(vec![
            ("id", PValue::Str(entry.id.clone())),
            ("bytes", PValue::Int(size)),
            ("sha256", PValue::Str(digest)),
            ("out", PValue::Str("-".to_string())),
        ]));
    }
    let out_path_obj = Path::new(out_path);
    check_writable_path(out_path_obj)?;
    if entry.size > max_output_bytes as i64 && !allow_large_output {
        return err(
            "oversized-output",
            format!(
                "entry {} is {} bytes, over max_output_bytes {max_output_bytes} (use --allow-large-output for out-of-band restore)",
                entry.id, entry.size
            ),
        );
    }
    if out_path_obj.exists() {
        if out_path_obj.is_dir() {
            return err(
                "bad-output",
                format!("output is a directory: {}", py_path_string(out_path_obj)),
            );
        }
        if !force {
            return err(
                "output-exists",
                format!(
                    "refusing to overwrite {} without --force",
                    py_path_string(out_path_obj)
                ),
            );
        }
    }
    let (tmp, mut file) = create_temp_file_near(out_path_obj)?;
    let result: EsResult<PValue> = (|| {
        let mut hasher = Sha256::new();
        let mut size: i64 = 0;
        iter_verified_chunks(store, &manifest, &entry, |chunk| {
            file.write_all(chunk)
                .map_err(|e| EvidenceStoreError::with_exit("io-error", format!("write: {e}"), 1))?;
            hasher.update(chunk);
            size += chunk.len() as i64;
            Ok(())
        })?;
        file.flush()
            .map_err(|e| EvidenceStoreError::with_exit("io-error", format!("flush: {e}"), 1))?;
        file.sync_all()
            .map_err(|e| EvidenceStoreError::with_exit("io-error", format!("fsync: {e}"), 1))?;
        let digest = digest_hex(&hasher.finalize());
        if size != entry.size || digest != entry.sha256 {
            return err_exit(
                "integrity-failure",
                format!("entry {}: restored bytes do not match manifest", entry.id),
                1,
            );
        }
        if size > max_output_bytes as i64 && !allow_large_output {
            return err(
                "oversized-output",
                format!("restored size {size} over max_output_bytes {max_output_bytes}"),
            );
        }
        drop(file);
        fs::rename(&tmp, out_path_obj).map_err(|e| {
            EvidenceStoreError::with_exit(
                "io-error",
                format!("cannot replace {}: {e}", py_path_string(out_path_obj)),
                1,
            )
        })?;
        Ok(PValue::obj(vec![
            ("id", PValue::Str(entry.id.clone())),
            ("bytes", PValue::Int(size)),
            ("sha256", PValue::Str(digest)),
            ("out", PValue::Str(py_path_string(out_path_obj))),
        ]))
    })();
    if result.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    result
}

fn collect_files(root: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    fn recurse(dir: &Path, out: &mut Vec<PathBuf>) {
        if let Ok(entries) = fs::read_dir(dir) {
            for entry in entries.flatten() {
                let path = entry.path();
                if path.is_dir() {
                    recurse(&path, out);
                } else if path.is_file() {
                    out.push(path);
                }
            }
        }
    }
    if root.is_dir() {
        recurse(root, &mut out);
    }
    out.sort();
    out
}

pub fn verify_store(
    store: &Path,
    ids: Option<&[String]>,
    strict_orphans: bool,
    max_store_file_bytes: usize,
) -> EsResult<PValue> {
    let (manifest, raw_manifest) = load_manifest(store, true)?.expect("required manifest");
    let mut errors: Vec<PValue> = Vec::new();
    let manifest_sha = sha256::hex(&raw_manifest);
    if raw_manifest.len() > max_store_file_bytes {
        errors.push(PValue::obj(vec![
            ("code", PValue::Str("manifest-too-large".to_string())),
            (
                "message",
                PValue::Str(format!("manifest is {} bytes", raw_manifest.len())),
            ),
        ]));
    }
    let codec = &manifest.settings.codec;
    let mut selected: Vec<&Entry> = Vec::new();
    if let Some(ids) = ids {
        let id_set: BTreeSet<String> = ids.iter().cloned().collect();
        for eid in id_set {
            match manifest.entries.iter().find(|e| e.id == eid) {
                Some(e) => selected.push(e),
                None => errors.push(PValue::obj(vec![
                    ("code", PValue::Str("not-found".to_string())),
                    (
                        "message",
                        PValue::Str(format!("no entry with id {}", gov_util::py_repr(&eid))),
                    ),
                ])),
            }
        }
    } else {
        selected = manifest.entries.iter().collect();
    }
    let mut report_entries: Vec<PValue> = Vec::new();
    let mut referenced: HashSet<String> = HashSet::new();
    let mut object_hashes: HashMap<String, String> = HashMap::new();
    let mut total_bytes: i64 = 0;
    for entry in selected {
        let mut entry_ok = true;
        let mut hasher = Sha256::new();
        let mut size: i64 = 0;
        let check: EsResult<()> = (|| {
            for (i, digest) in entry.chunks.iter().enumerate() {
                referenced.insert(digest.clone());
                let obj = object_path(store, digest, codec);
                if !obj.is_file() {
                    return err_exit(
                        "missing-object",
                        format!("entry {}: missing object {digest}", entry.id),
                        1,
                    );
                }
                let stored_size = obj.metadata().map(|m| m.len() as usize).unwrap_or(0);
                if stored_size > max_store_file_bytes {
                    return err_exit(
                        "object-too-large",
                        format!(
                            "entry {}: object {digest} is {stored_size} bytes over limit",
                            entry.id
                        ),
                        1,
                    );
                }
                let stored_bytes = fs::read(&obj).map_err(|e| {
                    EvidenceStoreError::with_exit(
                        "missing-object",
                        format!(
                            "entry {}: cannot read {}: {e}",
                            entry.id,
                            py_path_string(&obj)
                        ),
                        1,
                    )
                })?;
                let raw = if !object_hashes.contains_key(digest) {
                    let raw = decompress_bytes(&stored_bytes, codec)?;
                    let computed = sha256::hex(&raw);
                    if computed != *digest {
                        return err_exit(
                            "object-corrupt",
                            format!("object {digest} decompressed digest {computed}"),
                            1,
                        );
                    }
                    object_hashes.insert(digest.clone(), computed);
                    let declared = entry.chunk_sizes[i];
                    if raw.len() as i64 != declared {
                        return err_exit(
                            "object-corrupt",
                            format!(
                                "entry {}: object {digest} raw size {} != declared {declared}",
                                entry.id,
                                raw.len()
                            ),
                            1,
                        );
                    }
                    raw
                } else {
                    let raw = decompress_bytes(&stored_bytes, codec)?;
                    let declared = entry.chunk_sizes[i];
                    if raw.len() as i64 != declared {
                        return err_exit(
                            "object-corrupt",
                            format!(
                                "entry {}: object {digest} raw size {} != declared {declared}",
                                entry.id,
                                raw.len()
                            ),
                            1,
                        );
                    }
                    raw
                };
                hasher.update(&raw);
                size += raw.len() as i64;
            }
            let digest = digest_hex(&hasher.finalize());
            if size != entry.size || digest != entry.sha256 {
                return err_exit(
                    "entry-integrity",
                    format!(
                        "entry {}: rebuilt size/digest do not match manifest",
                        entry.id
                    ),
                    1,
                );
            }
            total_bytes += size;
            Ok(())
        })();
        if let Err(e) = check {
            entry_ok = false;
            errors.push(PValue::obj(vec![
                ("code", PValue::Str(e.code)),
                ("message", PValue::Str(e.message)),
            ]));
        }
        report_entries.push(PValue::obj(vec![
            ("id", PValue::Str(entry.id.clone())),
            ("ok", PValue::Bool(entry_ok)),
            ("bytes", PValue::Int(entry.size)),
            ("chunks", PValue::Int(entry.chunks.len() as i64)),
            ("sha256", PValue::Str(entry.sha256.clone())),
        ]));
    }
    let all_referenced: HashSet<String> = manifest
        .entries
        .iter()
        .flat_map(|e| e.chunks.iter().cloned())
        .collect();
    let obj_root = store.join("objects").join("sha256");
    let mut orphans: Vec<String> = Vec::new();
    let mut orphan_bytes: i64 = 0;
    for obj in collect_files(&obj_root) {
        let name = obj
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("")
            .to_string();
        let digest = name.split('.').next().unwrap_or("").to_string();
        if !all_referenced.contains(&digest) {
            orphans.push(digest);
            if let Ok(meta) = obj.metadata() {
                orphan_bytes += meta.len() as i64;
            }
        }
    }
    if strict_orphans && !orphans.is_empty() {
        errors.push(PValue::obj(vec![
            ("code", PValue::Str("orphan-objects".to_string())),
            (
                "message",
                PValue::Str(format!("{} unreferenced object(s)", orphans.len())),
            ),
        ]));
    }
    let ok = errors.is_empty();
    Ok(PValue::obj(vec![
        ("ok", PValue::Bool(ok)),
        ("store", PValue::Str(py_path_string(store))),
        ("manifest_sha256", PValue::Str(manifest_sha)),
        ("manifest_bytes", PValue::Int(raw_manifest.len() as i64)),
        ("entries_checked", PValue::Int(report_entries.len() as i64)),
        ("entries", PValue::Arr(report_entries)),
        ("objects_checked", PValue::Int(object_hashes.len() as i64)),
        ("bytes_checked", PValue::Int(total_bytes)),
        ("orphans", PValue::Int(orphans.len() as i64)),
        ("orphan_bytes", PValue::Int(orphan_bytes)),
        ("errors", PValue::Arr(errors)),
    ]))
}

pub fn stats_store(
    store: &Path,
    include_entries: bool,
    max_store_file_bytes: usize,
) -> EsResult<PValue> {
    let (manifest, raw_manifest) = load_manifest(store, true)?.expect("required manifest");
    let codec = &manifest.settings.codec;
    let manifest_bytes = raw_manifest.len() as i64;
    let manifest_sha = sha256::hex(&raw_manifest);
    let mut chunk_raw: BTreeMap<String, i64> = BTreeMap::new();
    let mut chunk_refs: BTreeMap<String, i64> = BTreeMap::new();
    let mut input_bytes: i64 = 0;
    let mut total_chunk_refs: i64 = 0;
    let mut entry_stats: Vec<PValue> = Vec::new();
    for entry in &manifest.entries {
        input_bytes += entry.size;
        total_chunk_refs += entry.chunks.len() as i64;
        for (digest, raw_size) in entry.chunks.iter().zip(entry.chunk_sizes.iter()) {
            if let Some(prev) = chunk_raw.get(digest) {
                if prev != raw_size {
                    return err_exit(
                        "bad-manifest",
                        format!(
                            "chunk {digest} declared {raw_size} bytes and {prev} bytes by different entries"
                        ),
                        1,
                    );
                }
            } else {
                chunk_raw.insert(digest.clone(), *raw_size);
            }
            *chunk_refs.entry(digest.clone()).or_insert(0) += 1;
        }
        if include_entries {
            entry_stats.push(PValue::obj(vec![
                ("id", PValue::Str(entry.id.clone())),
                ("bytes", PValue::Int(entry.size)),
                ("chunks", PValue::Int(entry.chunks.len() as i64)),
                ("sha256", PValue::Str(entry.sha256.clone())),
            ]));
        }
    }
    let mut stored_object_bytes: i64 = 0;
    let mut max_file_seen = manifest_bytes;
    let mut missing: Vec<String> = Vec::new();
    for (digest, _raw_size) in &chunk_raw {
        let obj = object_path(store, digest, codec);
        if !obj.is_file() {
            missing.push(digest.clone());
            continue;
        }
        match obj.metadata() {
            Ok(meta) => {
                let size = meta.len() as i64;
                stored_object_bytes += size;
                max_file_seen = max_file_seen.max(size);
            }
            Err(_) => {
                missing.push(digest.clone());
            }
        }
    }
    if !missing.is_empty() {
        return err_exit(
            "missing-object",
            format!(
                "{} referenced object(s) missing, first {}",
                missing.len(),
                missing[0]
            ),
            1,
        );
    }
    let all_referenced: HashSet<String> = chunk_raw.keys().cloned().collect();
    let mut orphan_files: i64 = 0;
    let mut orphan_bytes: i64 = 0;
    let obj_root = store.join("objects").join("sha256");
    for obj in collect_files(&obj_root) {
        let name = obj
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("")
            .to_string();
        let digest = name.split('.').next().unwrap_or("");
        if !all_referenced.contains(digest) {
            orphan_files += 1;
            if let Ok(meta) = obj.metadata() {
                orphan_bytes += meta.len() as i64;
            }
        }
    }
    let index_path = store.join("index.sqlite3");
    let index_bytes = if index_path.is_file() {
        index_path.metadata().map(|m| m.len() as i64).unwrap_or(0)
    } else {
        0
    };
    if index_path.is_file() {
        max_file_seen = max_file_seen.max(index_bytes);
    }
    let unique_raw_bytes: i64 = chunk_raw.values().sum();
    let dedup_saved_raw = input_bytes - unique_raw_bytes;
    let total_stored = stored_object_bytes + manifest_bytes + index_bytes;
    let shared_chunks: Vec<String> = chunk_refs
        .iter()
        .filter(|(_, n)| **n > 1)
        .map(|(d, _)| d.clone())
        .collect();
    let shared_saved_raw: i64 = shared_chunks
        .iter()
        .map(|d| chunk_raw[d] * (chunk_refs[d] - 1))
        .sum();
    let mut top_shared_rows: Vec<(i64, String, i64, i64)> = shared_chunks
        .iter()
        .map(|d| {
            let raw = chunk_raw[d];
            let refs = chunk_refs[d];
            (raw * (refs - 1), d.clone(), raw, refs)
        })
        .collect();
    top_shared_rows.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
    let top_shared: Vec<PValue> = top_shared_rows
        .into_iter()
        .take(5)
        .map(|(saved, digest, raw_bytes, refs)| {
            PValue::obj(vec![
                ("digest", PValue::Str(digest)),
                ("raw_bytes", PValue::Int(raw_bytes)),
                ("refs", PValue::Int(refs)),
                ("saved_raw_bytes", PValue::Int(saved)),
            ])
        })
        .collect();
    let ratio = |num: i64, den: i64| -> PValue {
        if den == 0 {
            PValue::Null
        } else {
            PValue::Float(num as f64 / den as f64)
        }
    };
    Ok(PValue::obj(vec![
        ("schema", PValue::Str(STATS_SCHEMA.to_string())),
        ("store", PValue::Str(py_path_string(store))),
        ("manifest_sha256", PValue::Str(manifest_sha)),
        ("manifest_bytes", PValue::Int(manifest_bytes)),
        ("entries", PValue::Int(manifest.entries.len() as i64)),
        ("input_bytes", PValue::Int(input_bytes)),
        ("chunk_refs_total", PValue::Int(total_chunk_refs)),
        ("unique_chunks", PValue::Int(chunk_raw.len() as i64)),
        ("unique_raw_chunk_bytes", PValue::Int(unique_raw_bytes)),
        ("dedup_saved_raw_bytes", PValue::Int(dedup_saved_raw)),
        (
            "chunk_dedup_fraction",
            if input_bytes != 0 {
                PValue::Float(dedup_saved_raw as f64 / input_bytes as f64)
            } else {
                PValue::Float(0.0)
            },
        ),
        ("stored_object_bytes", PValue::Int(stored_object_bytes)),
        ("stored_total_bytes", PValue::Int(total_stored)),
        ("index_bytes", PValue::Int(index_bytes)),
        ("compression_ratio", ratio(input_bytes, stored_object_bytes)),
        ("overall_ratio", ratio(input_bytes, total_stored)),
        ("shared_chunks", PValue::Int(shared_chunks.len() as i64)),
        ("shared_saved_raw_bytes", PValue::Int(shared_saved_raw)),
        ("top_shared_chunks", PValue::Arr(top_shared)),
        ("orphan_objects", PValue::Int(orphan_files)),
        ("orphan_bytes", PValue::Int(orphan_bytes)),
        (
            "max_store_file_bytes",
            PValue::Int(max_store_file_bytes as i64),
        ),
        ("largest_stored_file_bytes", PValue::Int(max_file_seen)),
        (
            "within_commit_limit",
            PValue::Bool(max_file_seen <= max_store_file_bytes as i64),
        ),
        (
            "entries_detail",
            if include_entries {
                PValue::Arr(entry_stats)
            } else {
                PValue::Null
            },
        ),
    ]))
}

// ---------------------------------------------------------------------------
// SQLite index (system libsqlite3 C API, same version as Python sqlite3)
// ---------------------------------------------------------------------------

#[repr(C)]
struct Sqlite3Opaque {
    _private: [u8; 0],
}
#[repr(C)]
struct Sqlite3StmtOpaque {
    _private: [u8; 0],
}

#[link(name = "sqlite3")]
extern "C" {
    fn sqlite3_open_v2(
        filename: *const c_char,
        db: *mut *mut Sqlite3Opaque,
        flags: c_int,
        zvfs: *const c_char,
    ) -> c_int;
    fn sqlite3_close(db: *mut Sqlite3Opaque) -> c_int;
    fn sqlite3_exec(
        db: *mut Sqlite3Opaque,
        sql: *const c_char,
        callback: *const c_void,
        arg: *mut c_void,
        errmsg: *mut *mut c_char,
    ) -> c_int;
    fn sqlite3_free(ptr: *mut c_void);
    fn sqlite3_errmsg(db: *mut Sqlite3Opaque) -> *const c_char;
    fn sqlite3_prepare_v2(
        db: *mut Sqlite3Opaque,
        sql: *const c_char,
        n_byte: c_int,
        stmt: *mut *mut Sqlite3StmtOpaque,
        tail: *mut *const c_char,
    ) -> c_int;
    fn sqlite3_step(stmt: *mut Sqlite3StmtOpaque) -> c_int;
    fn sqlite3_finalize(stmt: *mut Sqlite3StmtOpaque) -> c_int;
    fn sqlite3_bind_text(
        stmt: *mut Sqlite3StmtOpaque,
        idx: c_int,
        value: *const c_char,
        n: c_int,
        destructor: *const c_void,
    ) -> c_int;
    fn sqlite3_bind_int64(stmt: *mut Sqlite3StmtOpaque, idx: c_int, value: i64) -> c_int;
    fn sqlite3_bind_null(stmt: *mut Sqlite3StmtOpaque, idx: c_int) -> c_int;
    fn sqlite3_column_type(stmt: *mut Sqlite3StmtOpaque, col: c_int) -> c_int;
    fn sqlite3_column_text(stmt: *mut Sqlite3StmtOpaque, col: c_int) -> *const u8;
    fn sqlite3_column_bytes(stmt: *mut Sqlite3StmtOpaque, col: c_int) -> c_int;
    fn sqlite3_column_int64(stmt: *mut Sqlite3StmtOpaque, col: c_int) -> i64;
    fn sqlite3_column_count(stmt: *mut Sqlite3StmtOpaque) -> c_int;
}

const SQLITE_OK: c_int = 0;
const SQLITE_ROW: c_int = 100;
const SQLITE_DONE: c_int = 101;
const SQLITE_OPEN_READONLY: c_int = 1;
const SQLITE_OPEN_READWRITE: c_int = 2;
const SQLITE_OPEN_CREATE: c_int = 4;
const SQLITE_NULL: c_int = 5;
const SQLITE_INTEGER: c_int = 1;
const SQLITE_TRANSIENT: *const c_void = !0usize as *const c_void;

struct SqliteDb {
    db: *mut Sqlite3Opaque,
}

impl Drop for SqliteDb {
    fn drop(&mut self) {
        if !self.db.is_null() {
            unsafe {
                sqlite3_close(self.db);
            }
        }
    }
}

impl SqliteDb {
    fn open(path: &Path, flags: c_int) -> Result<Self, String> {
        use std::ffi::CString;
        let path_bytes = path.to_string_lossy();
        let c_path =
            CString::new(path_bytes.as_bytes()).map_err(|_| "path contains NUL".to_string())?;
        let mut db: *mut Sqlite3Opaque = std::ptr::null_mut();
        let rc = unsafe { sqlite3_open_v2(c_path.as_ptr(), &mut db, flags, std::ptr::null()) };
        if rc != SQLITE_OK {
            let msg = if !db.is_null() {
                let err = unsafe { sqlite3_errmsg(db) };
                let s = if err.is_null() {
                    "sqlite open failed".to_string()
                } else {
                    unsafe { std::ffi::CStr::from_ptr(err) }
                        .to_string_lossy()
                        .into_owned()
                };
                unsafe { sqlite3_close(db) };
                s
            } else {
                "sqlite open failed".to_string()
            };
            return Err(msg);
        }
        Ok(SqliteDb { db })
    }

    fn error(&self) -> String {
        unsafe {
            let err = sqlite3_errmsg(self.db);
            if err.is_null() {
                "sqlite error".to_string()
            } else {
                std::ffi::CStr::from_ptr(err).to_string_lossy().into_owned()
            }
        }
    }

    fn exec(&self, sql: &str) -> Result<(), String> {
        use std::ffi::CString;
        let c_sql = CString::new(sql.as_bytes()).map_err(|_| "SQL contains NUL".to_string())?;
        let mut errmsg: *mut c_char = std::ptr::null_mut();
        let rc = unsafe {
            sqlite3_exec(
                self.db,
                c_sql.as_ptr(),
                std::ptr::null(),
                std::ptr::null_mut(),
                &mut errmsg,
            )
        };
        if rc != SQLITE_OK {
            let msg = if !errmsg.is_null() {
                let s = unsafe { std::ffi::CStr::from_ptr(errmsg) }
                    .to_string_lossy()
                    .into_owned();
                unsafe { sqlite3_free(errmsg as *mut c_void) };
                s
            } else {
                self.error()
            };
            return Err(msg);
        }
        Ok(())
    }
}

#[derive(Clone, Debug)]
enum SqlParam<'a> {
    Text(&'a str),
    Int(i64),
    Null,
}

fn bind_params(
    db: &SqliteDb,
    stmt: *mut Sqlite3StmtOpaque,
    params: &[SqlParam],
) -> Result<(), String> {
    for (i, param) in params.iter().enumerate() {
        let idx = (i + 1) as c_int;
        let rc = match param {
            SqlParam::Text(s) => unsafe {
                sqlite3_bind_text(
                    stmt,
                    idx,
                    s.as_ptr() as *const c_char,
                    s.len() as c_int,
                    SQLITE_TRANSIENT,
                )
            },
            SqlParam::Int(v) => unsafe { sqlite3_bind_int64(stmt, idx, *v) },
            SqlParam::Null => unsafe { sqlite3_bind_null(stmt, idx) },
        };
        if rc != SQLITE_OK {
            return Err(db.error());
        }
    }
    Ok(())
}

fn run_sql(db: &SqliteDb, sql: &str, params: &[SqlParam]) -> Result<(), String> {
    use std::ffi::CString;
    let c_sql = CString::new(sql.as_bytes()).map_err(|_| "SQL contains NUL".to_string())?;
    let mut stmt: *mut Sqlite3StmtOpaque = std::ptr::null_mut();
    let rc =
        unsafe { sqlite3_prepare_v2(db.db, c_sql.as_ptr(), -1, &mut stmt, std::ptr::null_mut()) };
    if rc != SQLITE_OK {
        return Err(db.error());
    }
    let result = (|| {
        bind_params(db, stmt, params)?;
        let rc = unsafe { sqlite3_step(stmt) };
        if rc != SQLITE_DONE && rc != SQLITE_ROW {
            return Err(db.error());
        }
        Ok(())
    })();
    unsafe {
        sqlite3_finalize(stmt);
    }
    result
}

#[derive(Clone, Debug)]
enum SqlCell {
    Text(String),
    Int(i64),
    Null,
}

fn query_sql_rows(
    db: &SqliteDb,
    sql: &str,
    params: &[SqlParam],
) -> Result<Vec<Vec<SqlCell>>, String> {
    use std::ffi::CString;
    let c_sql = CString::new(sql.as_bytes()).map_err(|_| "SQL contains NUL".to_string())?;
    let mut stmt: *mut Sqlite3StmtOpaque = std::ptr::null_mut();
    let rc =
        unsafe { sqlite3_prepare_v2(db.db, c_sql.as_ptr(), -1, &mut stmt, std::ptr::null_mut()) };
    if rc != SQLITE_OK {
        return Err(db.error());
    }
    let result = (|| {
        bind_params(db, stmt, params)?;
        let ncols = unsafe { sqlite3_column_count(stmt) };
        let mut rows: Vec<Vec<SqlCell>> = Vec::new();
        loop {
            let rc = unsafe { sqlite3_step(stmt) };
            if rc == SQLITE_DONE {
                break;
            }
            if rc != SQLITE_ROW {
                return Err(db.error());
            }
            let mut row: Vec<SqlCell> = Vec::new();
            for col in 0..ncols {
                let typ = unsafe { sqlite3_column_type(stmt, col) };
                let cell = if typ == SQLITE_NULL {
                    SqlCell::Null
                } else if typ == SQLITE_INTEGER {
                    SqlCell::Int(unsafe { sqlite3_column_int64(stmt, col) })
                } else {
                    let ptr = unsafe { sqlite3_column_text(stmt, col) };
                    let len = unsafe { sqlite3_column_bytes(stmt, col) } as usize;
                    if ptr.is_null() {
                        SqlCell::Null
                    } else {
                        let bytes = unsafe { std::slice::from_raw_parts(ptr, len) };
                        SqlCell::Text(String::from_utf8_lossy(bytes).into_owned())
                    }
                };
                row.push(cell);
            }
            rows.push(row);
        }
        Ok(rows)
    })();
    unsafe {
        sqlite3_finalize(stmt);
    }
    result
}

fn cell_text(cell: &SqlCell) -> Option<String> {
    match cell {
        SqlCell::Text(s) => Some(s.clone()),
        SqlCell::Int(i) => Some(i.to_string()),
        SqlCell::Null => None,
    }
}

fn cell_int(cell: &SqlCell) -> i64 {
    match cell {
        SqlCell::Int(i) => *i,
        SqlCell::Text(s) => s.parse().unwrap_or(0),
        SqlCell::Null => 0,
    }
}

pub fn build_index(
    store: &Path,
    index_path: Option<&Path>,
    max_store_file_bytes: usize,
) -> EsResult<PValue> {
    let (manifest, raw_manifest) = load_manifest(store, true)?.expect("required manifest");
    let manifest_sha = sha256::hex(&raw_manifest);
    let idx = index_path
        .map(PathBuf::from)
        .unwrap_or_else(|| store.join("index.sqlite3"));
    check_writable_path(&idx)?;
    let (tmp, file) = create_temp_file_near(&idx)?;
    drop(file);
    let result: EsResult<PValue> = (|| {
        let db = SqliteDb::open(&tmp, SQLITE_OPEN_READWRITE | SQLITE_OPEN_CREATE).map_err(|e| {
            EvidenceStoreError::with_exit(
                "bad-index",
                format!("cannot open index {}: {e}", py_path_string(&idx)),
                1,
            )
        })?;
        let schema = "PRAGMA journal_mode=OFF;
PRAGMA synchronous=OFF;
CREATE TABLE metadata(key TEXT PRIMARY KEY, value TEXT NOT NULL);
CREATE TABLE entries(
    id TEXT PRIMARY KEY,
    sha256 TEXT NOT NULL,
    size INTEGER NOT NULL,
    media_type TEXT NOT NULL,
    workload TEXT,
    kind TEXT,
    source_path TEXT NOT NULL
);
CREATE TABLE entry_refs(
    entry_id TEXT NOT NULL,
    ref TEXT NOT NULL,
    PRIMARY KEY(entry_id, ref)
);
CREATE TABLE chunks(
    entry_id TEXT NOT NULL,
    seq INTEGER NOT NULL,
    digest TEXT NOT NULL,
    raw_bytes INTEGER NOT NULL,
    PRIMARY KEY(entry_id, seq)
);
CREATE INDEX entries_sha256 ON entries(sha256);
CREATE INDEX entries_workload ON entries(workload);
CREATE INDEX entries_source_path ON entries(source_path);
CREATE INDEX entry_refs_ref ON entry_refs(ref);
CREATE INDEX chunks_digest ON chunks(digest);";
        db.exec(schema).map_err(|e| {
            EvidenceStoreError::with_exit("bad-index", format!("index schema failed: {e}"), 1)
        })?;
        db.exec("BEGIN;").map_err(|e| {
            EvidenceStoreError::with_exit("bad-index", format!("index begin failed: {e}"), 1)
        })?;
        let insert_meta = "INSERT INTO metadata(key, value) VALUES (?, ?)";
        for (k, v) in [
            ("schema", SCHEMA.to_string()),
            ("manifest_sha256", manifest_sha.clone()),
            ("manifest_bytes", raw_manifest.len().to_string()),
            ("entry_count", manifest.entries.len().to_string()),
        ] {
            run_sql(&db, insert_meta, &[SqlParam::Text(&k), SqlParam::Text(&v)])
                .map_err(|e| EvidenceStoreError::with_exit("bad-index", e, 1))?;
        }
        let insert_entry = "INSERT INTO entries(id, sha256, size, media_type, workload, kind, source_path) VALUES (?, ?, ?, ?, ?, ?, ?)";
        let insert_ref = "INSERT OR IGNORE INTO entry_refs(entry_id, ref) VALUES (?, ?)";
        let insert_chunk =
            "INSERT INTO chunks(entry_id, seq, digest, raw_bytes) VALUES (?, ?, ?, ?)";
        for e in &manifest.entries {
            run_sql(
                &db,
                insert_entry,
                &[
                    SqlParam::Text(&e.id),
                    SqlParam::Text(&e.sha256),
                    SqlParam::Int(e.size),
                    SqlParam::Text(&e.media_type),
                    match &e.workload {
                        Some(w) => SqlParam::Text(w),
                        None => SqlParam::Null,
                    },
                    match &e.kind {
                        Some(k) => SqlParam::Text(k),
                        None => SqlParam::Null,
                    },
                    SqlParam::Text(&e.source_path),
                ],
            )
            .map_err(|e| EvidenceStoreError::with_exit("bad-index", e, 1))?;
            for r in &e.references {
                run_sql(&db, insert_ref, &[SqlParam::Text(&e.id), SqlParam::Text(r)])
                    .map_err(|e| EvidenceStoreError::with_exit("bad-index", e, 1))?;
            }
            for (seq, (digest, raw_bytes)) in e.chunks.iter().zip(e.chunk_sizes.iter()).enumerate()
            {
                run_sql(
                    &db,
                    insert_chunk,
                    &[
                        SqlParam::Text(&e.id),
                        SqlParam::Int(seq as i64),
                        SqlParam::Text(digest),
                        SqlParam::Int(*raw_bytes),
                    ],
                )
                .map_err(|e| EvidenceStoreError::with_exit("bad-index", e, 1))?;
            }
        }
        db.exec("COMMIT;").map_err(|e| {
            EvidenceStoreError::with_exit("bad-index", format!("index commit failed: {e}"), 1)
        })?;
        drop(db);
        let size = fs::metadata(&tmp).map(|m| m.len() as usize).unwrap_or(0);
        if size > max_store_file_bytes {
            return err(
                "index-too-large",
                format!("index would be {size} bytes, over limit {max_store_file_bytes}"),
            );
        }
        fs::rename(&tmp, &idx).map_err(|e| {
            EvidenceStoreError::with_exit(
                "io-error",
                format!("cannot replace {}: {e}", py_path_string(&idx)),
                1,
            )
        })?;
        Ok(PValue::obj(vec![
            ("status", PValue::Str("ok".to_string())),
            ("index", PValue::Str(py_path_string(&idx))),
            ("index_bytes", PValue::Int(size as i64)),
            ("entries", PValue::Int(manifest.entries.len() as i64)),
            ("manifest_sha256", PValue::Str(manifest_sha.clone())),
            (
                "within_commit_limit",
                PValue::Bool(size <= max_store_file_bytes),
            ),
        ]))
    })();
    if result.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    result
}

pub fn lookup_index(
    store: &Path,
    entry_id: Option<&str>,
    sha256_req: Option<&str>,
    path: Option<&str>,
    workload: Option<&str>,
    ref_name: Option<&str>,
    chunk_digest: Option<&str>,
    digest: Option<&str>,
) -> EsResult<PValue> {
    let manifest_path = store.join("manifest.json");
    if !manifest_path.is_file() {
        return err(
            "missing-manifest",
            format!("no manifest at {}", py_path_string(&manifest_path)),
        );
    }
    let manifest_sha = sha256_file_bytes(&manifest_path)?;
    let idx = store.join("index.sqlite3");
    if !idx.is_file() {
        return err(
            "missing-index",
            format!("no index at {}; run 'index' first", py_path_string(&idx)),
        );
    }
    let count = [
        entry_id.is_some(),
        sha256_req.is_some(),
        path.is_some(),
        workload.is_some(),
        ref_name.is_some(),
        chunk_digest.is_some(),
        digest.is_some(),
    ]
    .iter()
    .filter(|b| **b)
    .count();
    if count != 1 {
        return err(
            "bad-query",
            "lookup requires exactly one of --id, --sha256, --path, --workload, --ref, --chunk-digest, --digest",
        );
    }
    for (label, value) in [
        ("sha256", sha256_req),
        ("chunk-digest", chunk_digest),
        ("digest", digest),
    ] {
        if let Some(v) = value {
            if !is_hex64_lower(v) {
                return err(
                    "bad-digest",
                    format!("{label} must be 64 lowercase hex characters"),
                );
            }
        }
    }
    let db = SqliteDb::open(&idx, SQLITE_OPEN_READONLY).map_err(|e| {
        EvidenceStoreError::with_exit(
            "bad-index",
            format!("cannot open index {}: {e}", py_path_string(&idx)),
            1,
        )
    })?;
    let meta_rows = query_sql_rows(&db, "SELECT key, value FROM metadata", &[]).map_err(|e| {
        EvidenceStoreError::with_exit("bad-index", format!("cannot read index metadata: {e}"), 1)
    })?;
    let mut meta: HashMap<String, String> = HashMap::new();
    for row in meta_rows {
        if row.len() >= 2 {
            if let (Some(k), Some(v)) = (cell_text(&row[0]), cell_text(&row[1])) {
                meta.insert(k, v);
            }
        }
    }
    if meta.get("manifest_sha256") != Some(&manifest_sha) {
        let built = meta
            .get("manifest_sha256")
            .cloned()
            .unwrap_or_else(|| "None".to_string());
        return err_exit(
            "stale-index",
            format!("index was built from manifest {built} but current is {manifest_sha}"),
            1,
        );
    }
    let base_sql = "SELECT id, sha256, size, media_type, workload, kind, source_path FROM entries";
    let rows: Vec<Vec<SqlCell>> = if let Some(id) = entry_id {
        query_sql_rows(&db, &format!("{base_sql} WHERE id = ?"), &[SqlParam::Text(id)])
    } else if let Some(sha) = sha256_req {
        query_sql_rows(
            &db,
            &format!("{base_sql} WHERE sha256 = ? ORDER BY id"),
            &[SqlParam::Text(sha)],
        )
    } else if let Some(raw_path) = path {
        let wanted = display_path(Path::new(raw_path), None);
        query_sql_rows(
            &db,
            &format!("{base_sql} WHERE source_path = ? OR id = ? ORDER BY id"),
            &[SqlParam::Text(&wanted), SqlParam::Text(raw_path)],
        )
    } else if let Some(wl) = workload {
        query_sql_rows(
            &db,
            &format!("{base_sql} WHERE workload = ? ORDER BY id"),
            &[SqlParam::Text(wl)],
        )
    } else if let Some(r) = ref_name {
        query_sql_rows(
            &db,
            &format!(
                "{base_sql} WHERE id IN (SELECT entry_id FROM entry_refs WHERE ref = ?) ORDER BY id"
            ),
            &[SqlParam::Text(r)],
        )
    } else if let Some(chunk) = chunk_digest {
        query_sql_rows(
            &db,
            &format!(
                "{base_sql} WHERE id IN (SELECT entry_id FROM chunks WHERE digest = ?) ORDER BY id"
            ),
            &[SqlParam::Text(chunk)],
        )
    } else {
        let dg = digest.unwrap_or("");
        query_sql_rows(
            &db,
            &format!(
                "{base_sql} WHERE sha256 = ? OR id IN (SELECT entry_id FROM chunks WHERE digest = ?) ORDER BY id"
            ),
            &[SqlParam::Text(dg), SqlParam::Text(dg)],
        )
    }
    .map_err(|e| {
        EvidenceStoreError::with_exit("bad-index", format!("index query failed: {e}"), 1)
    })?;
    let mut results: Vec<PValue> = Vec::new();
    for row in rows {
        if row.len() < 7 {
            continue;
        }
        let eid = cell_text(&row[0]).unwrap_or_default();
        let dg = cell_text(&row[1]).unwrap_or_default();
        let size = cell_int(&row[2]);
        let media = cell_text(&row[3]).unwrap_or_default();
        let wl = cell_text(&row[4]);
        let kd = cell_text(&row[5]);
        let sp = cell_text(&row[6]).unwrap_or_default();
        let ref_rows = query_sql_rows(
            &db,
            "SELECT ref FROM entry_refs WHERE entry_id = ? ORDER BY ref",
            &[SqlParam::Text(&eid)],
        )
        .map_err(|e| EvidenceStoreError::with_exit("bad-index", e, 1))?;
        let refs: Vec<PValue> = ref_rows
            .iter()
            .filter_map(|r| r.first().and_then(cell_text))
            .map(PValue::Str)
            .collect();
        let count_rows = query_sql_rows(
            &db,
            "SELECT COUNT(*) FROM chunks WHERE entry_id = ?",
            &[SqlParam::Text(&eid)],
        )
        .map_err(|e| EvidenceStoreError::with_exit("bad-index", e, 1))?;
        let chunk_count = count_rows
            .first()
            .and_then(|r| r.first())
            .map(cell_int)
            .unwrap_or(0);
        let mut members = vec![
            ("id", PValue::Str(eid)),
            ("sha256", PValue::Str(dg)),
            ("size", PValue::Int(size)),
            ("media_type", PValue::Str(media)),
            ("workload", wl.map(PValue::Str).unwrap_or(PValue::Null)),
            ("kind", kd.map(PValue::Str).unwrap_or(PValue::Null)),
            ("source_path", PValue::Str(sp)),
            ("references", PValue::Arr(refs)),
            ("chunks", PValue::Int(chunk_count)),
        ];
        if let Some(cd) = chunk_digest {
            members.push(("matched_chunk_digest", PValue::Str(cd.to_string())));
        }
        results.push(PValue::obj(members));
    }
    let mut query_members = Vec::new();
    if let Some(v) = entry_id {
        query_members.push(("id", PValue::Str(v.to_string())));
    }
    if let Some(v) = sha256_req {
        query_members.push(("sha256", PValue::Str(v.to_string())));
    }
    if let Some(v) = path {
        query_members.push(("path", PValue::Str(v.to_string())));
    }
    if let Some(v) = workload {
        query_members.push(("workload", PValue::Str(v.to_string())));
    }
    if let Some(v) = ref_name {
        query_members.push(("ref", PValue::Str(v.to_string())));
    }
    if let Some(v) = chunk_digest {
        query_members.push(("chunk_digest", PValue::Str(v.to_string())));
    }
    if let Some(v) = digest {
        query_members.push(("digest", PValue::Str(v.to_string())));
    }
    let index_bytes = idx.metadata().map(|m| m.len() as i64).unwrap_or(0);
    Ok(PValue::obj(vec![
        ("store", PValue::Str(py_path_string(store))),
        ("manifest_sha256", PValue::Str(manifest_sha)),
        ("index_bytes", PValue::Int(index_bytes)),
        ("query", PValue::obj(query_members)),
        ("results", PValue::Arr(results)),
    ]))
}

// ---------------------------------------------------------------------------
// Streaming JSON / JSONL summary analysis
// ---------------------------------------------------------------------------

type BlockProvider<'a> = &'a mut dyn FnMut() -> EsResult<Option<Vec<u8>>>;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TokenKind {
    Punct,
    String,
    Number,
    Literal,
}

struct TokenReader<'a> {
    provider: &'a mut dyn FnMut() -> EsResult<Option<Vec<u8>>>,
    max_token_bytes: usize,
    buf: Vec<u8>,
    pos: usize,
    eof: bool,
}

fn is_json_ws(b: u8) -> bool {
    matches!(b, b' ' | b'\t' | b'\n' | b'\r' | 0x0b | 0x0c)
}

fn is_valid_token_start(b: u8) -> bool {
    matches!(
        b,
        b'"' | b'{' | b'[' | b'-' | b'0'..=b'9' | b't' | b'f' | b'n' | b'I' | b'N'
    )
}

fn match_token_at(buf: &[u8], start: usize) -> Option<(TokenKind, usize, usize)> {
    let mut p = start;
    while p < buf.len() && is_json_ws(buf[p]) {
        p += 1;
    }
    if p >= buf.len() {
        return None;
    }
    let tok_start = p;
    let b = buf[p];
    if matches!(b, b'{' | b'}' | b'[' | b']' | b':' | b',') {
        return Some((TokenKind::Punct, tok_start, p + 1));
    }
    if b == b'"' {
        let mut i = p + 1;
        while i < buf.len() {
            let c = buf[i];
            if c == b'"' {
                return Some((TokenKind::String, tok_start, i + 1));
            }
            if c == b'\\' {
                if i + 1 >= buf.len() {
                    return None;
                }
                if buf[i + 1] == b'\n' {
                    return None;
                }
                i += 2;
                continue;
            }
            i += 1;
        }
        return None;
    }
    if b == b'-' || b.is_ascii_digit() {
        let mut i = p;
        if buf[i] == b'-' {
            i += 1;
            if i >= buf.len() {
                // Could be -Infinity literal; try literal below.
                if "-Infinity".as_bytes().starts_with(&buf[p..]) {
                    return None;
                }
                return None;
            }
        }
        if i < buf.len() && buf[i].is_ascii_digit() {
            if buf[i] == b'0' {
                i += 1;
            } else {
                while i < buf.len() && buf[i].is_ascii_digit() {
                    i += 1;
                }
            }
            // optional fraction
            if i < buf.len() && buf[i] == b'.' {
                if i + 1 < buf.len() && buf[i + 1].is_ascii_digit() {
                    i += 1;
                    while i < buf.len() && buf[i].is_ascii_digit() {
                        i += 1;
                    }
                }
            }
            // optional exponent
            if i < buf.len() && (buf[i] == b'e' || buf[i] == b'E') {
                let mut j = i + 1;
                if j < buf.len() && (buf[j] == b'+' || buf[j] == b'-') {
                    j += 1;
                }
                if j < buf.len() && buf[j].is_ascii_digit() {
                    while j < buf.len() && buf[j].is_ascii_digit() {
                        j += 1;
                    }
                    i = j;
                }
            }
            return Some((TokenKind::Number, tok_start, i));
        }
        // fall through to literal -Infinity
    }
    for (lit, kind) in [
        ("true", TokenKind::Literal),
        ("false", TokenKind::Literal),
        ("null", TokenKind::Literal),
        ("Infinity", TokenKind::Literal),
        ("-Infinity", TokenKind::Literal),
        ("NaN", TokenKind::Literal),
    ] {
        let bytes = lit.as_bytes();
        if buf[p..].starts_with(bytes) {
            return Some((kind, tok_start, p + bytes.len()));
        }
    }
    None
}

impl<'a> TokenReader<'a> {
    fn new(
        provider: &'a mut dyn FnMut() -> EsResult<Option<Vec<u8>>>,
        max_token_bytes: usize,
    ) -> Self {
        TokenReader {
            provider,
            max_token_bytes,
            buf: Vec::new(),
            pos: 0,
            eof: false,
        }
    }

    fn next_token(&mut self) -> EsResult<Option<(TokenKind, Vec<u8>)>> {
        loop {
            if let Some((kind, start, end)) = match_token_at(&self.buf, self.pos) {
                if !self.eof
                    && kind == TokenKind::Number
                    && (end == self.buf.len()
                        || matches!(self.buf.get(end), Some(b'.') | Some(b'e') | Some(b'E')))
                {
                    // Wait for more bytes.
                } else if !self.eof && kind == TokenKind::Literal && end == self.buf.len() {
                    // Wait for more bytes.
                } else {
                    let token = self.buf[start..end].to_vec();
                    self.pos = end;
                    return Ok(Some((kind, token)));
                }
            } else {
                let rem = &self.buf[self.pos..];
                let mut k = 0;
                while k < rem.len() && is_json_ws(rem[k]) {
                    k += 1;
                }
                if k < rem.len() && !self.eof && !is_valid_token_start(rem[k]) {
                    let shown = &rem[k..rem.len().min(k + 16)];
                    return err_exit(
                        "json-stream-error",
                        format!(
                            "unexpected byte at offset: {}",
                            gov_util::py_repr(&String::from_utf8_lossy(shown))
                        ),
                        1,
                    );
                }
            }
            if self.eof {
                let rem = &self.buf[self.pos..];
                let mut k = 0;
                while k < rem.len() && is_json_ws(rem[k]) {
                    k += 1;
                }
                if k < rem.len() {
                    let shown = &rem[k..rem.len().min(k + 32)];
                    return err_exit(
                        "json-stream-error",
                        format!(
                            "invalid/incomplete trailing JSON token: {}",
                            gov_util::py_repr(&String::from_utf8_lossy(shown))
                        ),
                        1,
                    );
                }
                return Ok(None);
            }
            if self.pos > 0 {
                self.buf.drain(..self.pos);
                self.pos = 0;
            }
            if self.buf.len() > self.max_token_bytes {
                return err_exit(
                    "token-too-large",
                    format!(
                        "unfinished JSON token exceeds {} bytes",
                        self.max_token_bytes
                    ),
                    1,
                );
            }
            match (self.provider)()? {
                Some(chunk) => {
                    if !chunk.is_empty() {
                        self.buf.extend_from_slice(&chunk);
                    }
                }
                None => {
                    self.eof = true;
                }
            }
        }
    }
}

fn decode_json_string_token(token: &[u8]) -> Result<String, String> {
    if token.len() < 2 || token[0] != b'"' || token[token.len() - 1] != b'"' {
        return Err("not a JSON string token".to_string());
    }
    let inner = &token[1..token.len() - 1];
    let mut out: Vec<u8> = Vec::with_capacity(inner.len());
    let mut i = 0usize;
    while i < inner.len() {
        let b = inner[i];
        if b < 0x20 {
            return Err("unescaped control character".to_string());
        }
        if b != b'\\' {
            out.push(b);
            i += 1;
            continue;
        }
        i += 1;
        if i >= inner.len() {
            return Err("truncated escape".to_string());
        }
        let esc = inner[i];
        i += 1;
        match esc {
            b'"' => out.push(b'"'),
            b'\\' => out.push(b'\\'),
            b'/' => out.push(b'/'),
            b'b' => out.push(0x08),
            b'f' => out.push(0x0c),
            b'n' => out.push(b'\n'),
            b'r' => out.push(b'\r'),
            b't' => out.push(b'\t'),
            b'u' => {
                if i + 4 > inner.len() {
                    return Err("truncated unicode escape".to_string());
                }
                let hex = std::str::from_utf8(&inner[i..i + 4])
                    .map_err(|_| "bad unicode escape".to_string())?;
                let mut code =
                    u32::from_str_radix(hex, 16).map_err(|_| "bad unicode escape".to_string())?;
                i += 4;
                if (0xD800..=0xDBFF).contains(&code) {
                    if i + 6 > inner.len() || inner[i] != b'\\' || inner[i + 1] != b'u' {
                        return Err("lone high surrogate".to_string());
                    }
                    let hex2 = std::str::from_utf8(&inner[i + 2..i + 6])
                        .map_err(|_| "bad unicode escape".to_string())?;
                    let low = u32::from_str_radix(hex2, 16)
                        .map_err(|_| "bad unicode escape".to_string())?;
                    if !(0xDC00..=0xDFFF).contains(&low) {
                        return Err("bad low surrogate".to_string());
                    }
                    i += 6;
                    code = 0x10000 + ((code - 0xD800) << 10) + (low - 0xDC00);
                } else if (0xDC00..=0xDFFF).contains(&code) {
                    return Err("lone low surrogate".to_string());
                }
                let ch =
                    char::from_u32(code).ok_or_else(|| "invalid unicode scalar".to_string())?;
                let mut buf = [0u8; 4];
                out.extend_from_slice(ch.encode_utf8(&mut buf).as_bytes());
            }
            _ => return Err("invalid escape".to_string()),
        }
    }
    String::from_utf8(out).map_err(|_| "invalid UTF-8".to_string())
}

#[derive(Debug, Clone)]
struct NumStat {
    count: i64,
    min: Option<PValue>,
    max: Option<PValue>,
    last: Option<PValue>,
    non_finite: i64,
}

#[derive(Debug, Clone)]
struct ArrayStat {
    arrays: i64,
    total_elements: i64,
    max_length: i64,
}

pub struct SummaryAccumulator {
    max_numeric_fields: usize,
    max_schema_defs: usize,
    max_distinct_keys: usize,
    max_schemas_per_path: usize,
    objects: i64,
    arrays: i64,
    strings: i64,
    numbers: i64,
    booleans: i64,
    nulls: i64,
    non_finite_numbers: i64,
    max_depth: i64,
    top_level_keys: Vec<String>,
    root_keys_set: bool,
    array_stats: BTreeMap<String, ArrayStat>,
    schemas: BTreeMap<String, BTreeMap<String, i64>>,
    schema_defs: BTreeMap<String, Vec<String>>,
    numeric_fields: BTreeMap<String, NumStat>,
    keys_seen: HashSet<String>,
    keys_truncated: bool,
    numeric_truncated: bool,
    schema_truncated: bool,
    records: i64,
}

fn num_is_finite(v: &PValue) -> bool {
    match v {
        PValue::Float(f) => f.is_finite(),
        _ => true,
    }
}

fn num_cmp(a: &PValue, b: &PValue) -> std::cmp::Ordering {
    match (a, b) {
        (PValue::Int(x), PValue::Int(y)) => x.cmp(y),
        (PValue::UInt(x), PValue::UInt(y)) => x.cmp(y),
        (PValue::Int(x), PValue::UInt(y)) => {
            if *x < 0 {
                std::cmp::Ordering::Less
            } else {
                (*x as u64).cmp(y)
            }
        }
        (PValue::UInt(x), PValue::Int(y)) => {
            if *y < 0 {
                std::cmp::Ordering::Greater
            } else {
                x.cmp(&(*y as u64))
            }
        }
        _ => {
            let af = a.as_f64().unwrap_or(0.0);
            let bf = b.as_f64().unwrap_or(0.0);
            af.partial_cmp(&bf).unwrap_or(std::cmp::Ordering::Equal)
        }
    }
}

impl SummaryAccumulator {
    pub fn new(max_numeric_fields: usize) -> Self {
        SummaryAccumulator {
            max_numeric_fields,
            max_schema_defs: 128,
            max_distinct_keys: 100000,
            max_schemas_per_path: 256,
            objects: 0,
            arrays: 0,
            strings: 0,
            numbers: 0,
            booleans: 0,
            nulls: 0,
            non_finite_numbers: 0,
            max_depth: 0,
            top_level_keys: Vec::new(),
            root_keys_set: false,
            array_stats: BTreeMap::new(),
            schemas: BTreeMap::new(),
            schema_defs: BTreeMap::new(),
            numeric_fields: BTreeMap::new(),
            keys_seen: HashSet::new(),
            keys_truncated: false,
            numeric_truncated: false,
            schema_truncated: false,
            records: 0,
        }
    }

    fn note_key(&mut self, key: &str) {
        if !self.keys_seen.contains(key) {
            if self.keys_seen.len() < self.max_distinct_keys {
                self.keys_seen.insert(key.to_string());
            } else {
                self.keys_truncated = true;
            }
        }
    }

    fn note_depth(&mut self, depth: i64) {
        if depth > self.max_depth {
            self.max_depth = depth;
        }
    }

    fn object_complete(&mut self, path: &str, keys: &[String]) {
        self.objects += 1;
        if path.is_empty() && !self.root_keys_set {
            self.top_level_keys = keys.to_vec();
            self.root_keys_set = true;
        }
        let mut sorted_keys: Vec<&String> = keys.iter().collect();
        sorted_keys.sort();
        let canonical: Vec<&str> = sorted_keys.iter().map(|s| s.as_str()).collect();
        let sig = sha256::hex(canonical.join("\0").as_bytes());
        let per_path = self.schemas.entry(path.to_string()).or_default();
        if let Some(count) = per_path.get_mut(&sig) {
            *count += 1;
        } else if per_path.len() < self.max_schemas_per_path {
            per_path.insert(sig.clone(), 1);
        } else {
            self.schema_truncated = true;
        }
        if !self.schema_defs.contains_key(&sig) {
            if self.schema_defs.len() < self.max_schema_defs {
                self.schema_defs
                    .insert(sig, sorted_keys.into_iter().cloned().collect());
            } else {
                self.schema_truncated = true;
            }
        }
    }

    fn array_complete(&mut self, path: &str, length: i64) {
        self.arrays += 1;
        let stat = self
            .array_stats
            .entry(path.to_string())
            .or_insert(ArrayStat {
                arrays: 0,
                total_elements: 0,
                max_length: 0,
            });
        stat.arrays += 1;
        stat.total_elements += length;
        if length > stat.max_length {
            stat.max_length = length;
        }
    }

    fn number(&mut self, path: &str, value: PValue) {
        self.numbers += 1;
        let finite = num_is_finite(&value);
        if !finite {
            self.non_finite_numbers += 1;
        }
        if !self.numeric_fields.contains_key(path) {
            if self.numeric_fields.len() >= self.max_numeric_fields {
                self.numeric_truncated = true;
                return;
            }
            self.numeric_fields.insert(
                path.to_string(),
                NumStat {
                    count: 0,
                    min: None,
                    max: None,
                    last: None,
                    non_finite: 0,
                },
            );
        }
        let stat = self.numeric_fields.get_mut(path).unwrap();
        stat.count += 1;
        if finite {
            match &stat.min {
                Some(m) if num_cmp(&value, m) != std::cmp::Ordering::Less => {}
                _ => stat.min = Some(value.clone()),
            }
            match &stat.max {
                Some(m) if num_cmp(&value, m) != std::cmp::Ordering::Greater => {}
                _ => stat.max = Some(value.clone()),
            }
            stat.last = Some(value);
        } else {
            stat.non_finite += 1;
        }
    }

    fn string(&mut self) {
        self.strings += 1;
    }

    fn literal(&mut self, token: &[u8]) {
        if token == b"null" {
            self.nulls += 1;
        } else if token == b"true" || token == b"false" {
            self.booleans += 1;
        }
    }

    fn to_dict(&self, fmt: &str) -> PValue {
        let mut numeric_members: Vec<(String, PValue)> = Vec::new();
        let mut peaks: Vec<(PValue, String, PValue, i64, PValue)> = Vec::new();
        for (path, stat) in &self.numeric_fields {
            numeric_members.push((
                path.clone(),
                PValue::obj(vec![
                    ("count", PValue::Int(stat.count)),
                    ("min", stat.min.clone().unwrap_or(PValue::Null)),
                    ("max", stat.max.clone().unwrap_or(PValue::Null)),
                    ("last", stat.last.clone().unwrap_or(PValue::Null)),
                    ("non_finite", PValue::Int(stat.non_finite)),
                ]),
            ));
            let leaf = path.rsplit('.').next().unwrap_or(path);
            let leaf = leaf.rsplit("[]").next().unwrap_or(leaf);
            let lower = leaf.to_ascii_lowercase();
            let is_peak = ["peak", "max", "rss", "hwm", "memory", "pss", "vm"]
                .iter()
                .any(|needle| lower.contains(needle));
            if is_peak {
                if let Some(max_value) = &stat.max {
                    peaks.push((
                        max_value.clone(),
                        path.clone(),
                        stat.min.clone().unwrap_or(PValue::Null),
                        stat.count,
                        max_value.clone(),
                    ));
                }
            }
        }
        peaks.sort_by(|a, b| num_cmp(&b.0, &a.0).then(a.1.cmp(&b.1)));
        let peak_values: Vec<PValue> = peaks
            .into_iter()
            .take(32)
            .map(|(max_value, path, min_value, count, _)| {
                PValue::obj(vec![
                    ("path", PValue::Str(path)),
                    ("max", max_value),
                    ("min", min_value),
                    ("count", PValue::Int(count)),
                ])
            })
            .collect();
        let array_stats_members: Vec<(String, PValue)> = self
            .array_stats
            .iter()
            .map(|(path, stat)| {
                (
                    path.clone(),
                    PValue::obj(vec![
                        ("arrays", PValue::Int(stat.arrays)),
                        ("total_elements", PValue::Int(stat.total_elements)),
                        ("max_length", PValue::Int(stat.max_length)),
                    ]),
                )
            })
            .collect();
        let schemas_members: Vec<(String, PValue)> = self
            .schemas
            .iter()
            .map(|(path, per_path)| {
                (
                    path.clone(),
                    PValue::Obj(
                        per_path
                            .iter()
                            .map(|(sig, count)| (sig.clone(), PValue::Int(*count)))
                            .collect(),
                    ),
                )
            })
            .collect();
        let schema_defs_members: Vec<(String, PValue)> = self
            .schema_defs
            .iter()
            .map(|(sig, keys)| {
                (
                    sig.clone(),
                    PValue::Arr(keys.iter().cloned().map(PValue::Str).collect()),
                )
            })
            .collect();
        PValue::obj(vec![
            ("schema", PValue::Str(SUMMARY_SCHEMA.to_string())),
            ("format", PValue::Str(fmt.to_string())),
            ("records", PValue::Int(self.records)),
            (
                "top_level_keys",
                PValue::Arr(
                    self.top_level_keys
                        .iter()
                        .cloned()
                        .map(PValue::Str)
                        .collect(),
                ),
            ),
            (
                "counts",
                PValue::obj(vec![
                    ("objects", PValue::Int(self.objects)),
                    ("arrays", PValue::Int(self.arrays)),
                    ("strings", PValue::Int(self.strings)),
                    ("numbers", PValue::Int(self.numbers)),
                    ("booleans", PValue::Int(self.booleans)),
                    ("nulls", PValue::Int(self.nulls)),
                    ("non_finite_numbers", PValue::Int(self.non_finite_numbers)),
                    ("max_depth", PValue::Int(self.max_depth)),
                ]),
            ),
            ("array_stats", PValue::Obj(array_stats_members)),
            ("schemas", PValue::Obj(schemas_members)),
            ("schema_defs", PValue::Obj(schema_defs_members)),
            ("numeric_fields", PValue::Obj(numeric_members)),
            ("peak_metrics", PValue::Arr(peak_values)),
            ("distinct_keys", PValue::Int(self.keys_seen.len() as i64)),
            (
                "truncated",
                PValue::obj(vec![
                    ("keys", PValue::Bool(self.keys_truncated)),
                    ("numeric_fields", PValue::Bool(self.numeric_truncated)),
                    ("schemas", PValue::Bool(self.schema_truncated)),
                ]),
            ),
        ])
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum FrameKind {
    Object,
    Array,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum FrameState {
    KeyOrEnd,
    Key,
    Colon,
    Value,
    CommaOrEnd,
    ValueOrEnd,
}

struct Frame {
    kind: FrameKind,
    path: String,
    state: FrameState,
    keys: Vec<String>,
    pending_key: Option<String>,
    count: i64,
}

pub struct JsonStreamSummaryParser {
    acc: SummaryAccumulator,
    max_token_bytes: usize,
    stack: Vec<Frame>,
    root_done: bool,
    key_cache: HashMap<Vec<u8>, String>,
}

impl JsonStreamSummaryParser {
    pub fn new(acc: SummaryAccumulator) -> Self {
        JsonStreamSummaryParser {
            acc,
            max_token_bytes: 16 * 1024 * 1024,
            stack: Vec::new(),
            root_done: false,
            key_cache: HashMap::new(),
        }
    }

    fn child_path(frame: &Frame, key: &str) -> String {
        if frame.path.is_empty() {
            key.to_string()
        } else {
            format!("{}.{}", frame.path, key)
        }
    }

    fn elem_path(frame: &Frame) -> String {
        if frame.path.is_empty() {
            "[]".to_string()
        } else {
            format!("{}[]", frame.path)
        }
    }

    fn value_path(&self) -> String {
        let Some(parent) = self.stack.last() else {
            return String::new();
        };
        if parent.kind == FrameKind::Object {
            let key = parent.pending_key.as_deref().unwrap_or("None");
            Self::child_path(parent, key)
        } else {
            Self::elem_path(parent)
        }
    }

    fn complete_value(&mut self) {
        if self.stack.is_empty() {
            self.root_done = true;
            return;
        }
        let top = self.stack.last_mut().unwrap();
        if top.kind == FrameKind::Array {
            top.count += 1;
        }
        top.state = FrameState::CommaOrEnd;
    }

    fn push_container(&mut self, token: &[u8], path: String) {
        let kind = if token == b"{" {
            FrameKind::Object
        } else {
            FrameKind::Array
        };
        let state = if kind == FrameKind::Object {
            FrameState::KeyOrEnd
        } else {
            FrameState::ValueOrEnd
        };
        self.stack.push(Frame {
            kind,
            path,
            state,
            keys: Vec::new(),
            pending_key: None,
            count: 0,
        });
        let depth = self.stack.len() as i64;
        self.acc.note_depth(depth);
    }

    fn close_object(&mut self) {
        let frame = self.stack.pop().unwrap();
        self.acc.object_complete(&frame.path, &frame.keys);
        self.complete_value();
    }

    fn close_array(&mut self) {
        let frame = self.stack.pop().unwrap();
        self.acc.array_complete(&frame.path, frame.count);
        self.complete_value();
    }

    fn decode_key(&mut self, token: &[u8]) -> EsResult<String> {
        if let Some(v) = self.key_cache.get(token) {
            return Ok(v.clone());
        }
        let value = decode_json_string_token(token).map_err(|e| {
            let shown = &token[..token.len().min(80)];
            EvidenceStoreError::with_exit(
                "json-stream-error",
                format!(
                    "bad JSON key {}: {e}",
                    gov_util::py_repr(&String::from_utf8_lossy(shown))
                ),
                1,
            )
        })?;
        if self.key_cache.len() < 100000 {
            self.key_cache.insert(token.to_vec(), value.clone());
        }
        Ok(value)
    }

    fn scalar(&mut self, kind: TokenKind, token: &[u8], path: &str) -> EsResult<()> {
        match kind {
            TokenKind::String => self.acc.string(),
            TokenKind::Number => {
                let text = std::str::from_utf8(token).map_err(|_| {
                    EvidenceStoreError::with_exit("json-stream-error", "bad number", 1)
                })?;
                let value = parse_number_value(text).ok_or_else(|| {
                    EvidenceStoreError::with_exit(
                        "json-stream-error",
                        format!("bad number {}", gov_util::py_repr(text)),
                        1,
                    )
                })?;
                self.acc.number(path, value);
            }
            TokenKind::Literal => {
                if token == b"true" || token == b"false" || token == b"null" {
                    self.acc.literal(token);
                } else {
                    let text = std::str::from_utf8(token).map_err(|_| {
                        EvidenceStoreError::with_exit("json-stream-error", "bad literal", 1)
                    })?;
                    let value = match text {
                        "Infinity" => PValue::Float(f64::INFINITY),
                        "-Infinity" => PValue::Float(f64::NEG_INFINITY),
                        "NaN" => PValue::Float(f64::NAN),
                        _ => {
                            return err_exit(
                                "json-stream-error",
                                format!("bad literal {}", gov_util::py_repr(text)),
                                1,
                            )
                        }
                    };
                    self.acc.number(path, value);
                }
            }
            TokenKind::Punct => {
                return err_exit(
                    "json-stream-error",
                    format!(
                        "expected value, got {}",
                        gov_util::py_repr(&String::from_utf8_lossy(token))
                    ),
                    1,
                )
            }
        }
        self.complete_value();
        Ok(())
    }

    fn feed_value_token(&mut self, kind: TokenKind, token: &[u8]) -> EsResult<()> {
        if self.root_done {
            return err_exit("json-stream-error", "trailing value after root document", 1);
        }
        let path = self.value_path();
        if kind == TokenKind::Punct {
            if token == b"{" || token == b"[" {
                self.push_container(token, path);
            } else {
                return err_exit(
                    "json-stream-error",
                    format!(
                        "expected value, got {}",
                        gov_util::py_repr(&String::from_utf8_lossy(token))
                    ),
                    1,
                );
            }
        } else {
            self.scalar(kind, token, &path)?;
        }
        Ok(())
    }

    fn feed_token(&mut self, kind: TokenKind, token: &[u8]) -> EsResult<()> {
        if self.stack.is_empty() {
            if self.root_done {
                return err_exit("json-stream-error", "trailing JSON content", 1);
            }
            if kind == TokenKind::Punct && token != b"{" && token != b"[" {
                return err_exit(
                    "json-stream-error",
                    format!(
                        "unexpected root token {}",
                        gov_util::py_repr(&String::from_utf8_lossy(token))
                    ),
                    1,
                );
            }
            return self.feed_value_token(kind, token);
        }
        let top_kind = self.stack.last().unwrap().kind;
        let state = self.stack.last().unwrap().state;
        if top_kind == FrameKind::Object {
            match state {
                FrameState::KeyOrEnd | FrameState::Key => {
                    if kind == TokenKind::Punct && token == b"}" && state == FrameState::KeyOrEnd {
                        self.close_object();
                        return Ok(());
                    }
                    if kind != TokenKind::String {
                        return err_exit(
                            "json-stream-error",
                            format!(
                                "expected object key, got {}",
                                gov_util::py_repr(&String::from_utf8_lossy(token))
                            ),
                            1,
                        );
                    }
                    let key = self.decode_key(token)?;
                    let top = self.stack.last_mut().unwrap();
                    top.keys.push(key.clone());
                    top.pending_key = Some(key.clone());
                    top.state = FrameState::Colon;
                    self.acc.note_key(&key);
                }
                FrameState::Colon => {
                    if kind == TokenKind::Punct && token == b":" {
                        self.stack.last_mut().unwrap().state = FrameState::Value;
                    } else {
                        return err_exit(
                            "json-stream-error",
                            format!(
                                "expected ':', got {}",
                                gov_util::py_repr(&String::from_utf8_lossy(token))
                            ),
                            1,
                        );
                    }
                }
                FrameState::Value => {
                    if kind == TokenKind::Punct && token != b"{" && token != b"[" {
                        return err_exit(
                            "json-stream-error",
                            format!(
                                "expected value, got {}",
                                gov_util::py_repr(&String::from_utf8_lossy(token))
                            ),
                            1,
                        );
                    }
                    if kind == TokenKind::Punct {
                        self.feed_value_token(kind, token)?;
                    } else {
                        let path = {
                            let top = self.stack.last().unwrap();
                            let key = top.pending_key.as_deref().unwrap_or("None");
                            Self::child_path(top, key)
                        };
                        self.scalar(kind, token, &path)?;
                    }
                }
                FrameState::CommaOrEnd => {
                    if kind == TokenKind::Punct && token == b"," {
                        self.stack.last_mut().unwrap().state = FrameState::Key;
                    } else if kind == TokenKind::Punct && token == b"}" {
                        self.close_object();
                    } else {
                        return err_exit(
                            "json-stream-error",
                            format!(
                                "expected ',' or '}}', got {}",
                                gov_util::py_repr(&String::from_utf8_lossy(token))
                            ),
                            1,
                        );
                    }
                }
                _ => return err_exit("json-stream-error", "invalid parser state", 1),
            }
        } else {
            match state {
                FrameState::ValueOrEnd | FrameState::Value => {
                    if kind == TokenKind::Punct && token == b"]" && state == FrameState::ValueOrEnd
                    {
                        self.close_array();
                        return Ok(());
                    }
                    if kind == TokenKind::Punct && token != b"{" && token != b"[" {
                        return err_exit(
                            "json-stream-error",
                            format!(
                                "expected array value, got {}",
                                gov_util::py_repr(&String::from_utf8_lossy(token))
                            ),
                            1,
                        );
                    }
                    if kind == TokenKind::Punct {
                        self.feed_value_token(kind, token)?;
                    } else {
                        let path = Self::elem_path(self.stack.last().unwrap());
                        self.scalar(kind, token, &path)?;
                    }
                }
                FrameState::CommaOrEnd => {
                    if kind == TokenKind::Punct && token == b"," {
                        self.stack.last_mut().unwrap().state = FrameState::Value;
                    } else if kind == TokenKind::Punct && token == b"]" {
                        self.close_array();
                    } else {
                        return err_exit(
                            "json-stream-error",
                            format!(
                                "expected ',' or ']', got {}",
                                gov_util::py_repr(&String::from_utf8_lossy(token))
                            ),
                            1,
                        );
                    }
                }
                _ => return err_exit("json-stream-error", "invalid parser state", 1),
            }
        }
        Ok(())
    }

    pub fn run(
        &mut self,
        provider: &mut dyn FnMut() -> EsResult<Option<Vec<u8>>>,
    ) -> EsResult<PValue> {
        let mut reader = TokenReader::new(provider, self.max_token_bytes);
        while let Some((kind, token)) = reader.next_token()? {
            self.feed_token(kind, &token)?;
        }
        if !self.stack.is_empty() {
            return err_exit("json-stream-error", "unterminated JSON container", 1);
        }
        if !self.root_done {
            return err_exit("json-stream-error", "empty or incomplete JSON document", 1);
        }
        Ok(self.acc.to_dict("json"))
    }
}

fn parse_number_value(text: &str) -> Option<PValue> {
    if text.contains(['.', 'e', 'E']) {
        let v = text.parse::<f64>().ok()?;
        return Some(PValue::Float(v));
    }
    if let Ok(v) = text.parse::<i64>() {
        return Some(PValue::Int(v));
    }
    if let Ok(v) = text.parse::<u64>() {
        return Some(PValue::UInt(v));
    }
    let v = text.parse::<f64>().ok()?;
    Some(PValue::Float(v))
}

// JSONL DOM parser (Python json.loads-compatible subset)
#[derive(Debug, Clone)]
enum JVal {
    Null,
    Bool(bool),
    Num(PValue),
    Str(String),
    Arr(Vec<JVal>),
    Obj(Vec<(String, JVal)>),
}

struct LineParser<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl<'a> LineParser<'a> {
    fn new(bytes: &'a [u8]) -> Self {
        LineParser { bytes, pos: 0 }
    }
    fn ws(&mut self) {
        while self.pos < self.bytes.len() && is_json_ws(self.bytes[self.pos]) {
            self.pos += 1;
        }
    }
    fn parse_value(&mut self) -> Result<JVal, String> {
        self.ws();
        if self.pos >= self.bytes.len() {
            return Err("unexpected end".to_string());
        }
        match self.bytes[self.pos] {
            b'{' => self.parse_object(),
            b'[' => self.parse_array(),
            b'"' => self.parse_string_val(),
            b't' => self.literal("true", JVal::Bool(true)),
            b'f' => self.literal("false", JVal::Bool(false)),
            b'n' => self.literal("null", JVal::Null),
            b'N' => self.literal("NaN", JVal::Num(PValue::Float(f64::NAN))),
            b'I' => self.literal("Infinity", JVal::Num(PValue::Float(f64::INFINITY))),
            b'-' | b'0'..=b'9' => self.parse_number(),
            other => Err(format!("unexpected byte {other}")),
        }
    }
    fn literal(&mut self, text: &str, value: JVal) -> Result<JVal, String> {
        let bytes = text.as_bytes();
        if self.bytes[self.pos..].starts_with(bytes) {
            self.pos += bytes.len();
            Ok(value)
        } else {
            Err(format!("expected {text}"))
        }
    }
    fn parse_string_token(&mut self) -> Result<String, String> {
        if self.pos >= self.bytes.len() || self.bytes[self.pos] != b'"' {
            return Err("expected string".to_string());
        }
        let start = self.pos;
        let mut i = self.pos + 1;
        while i < self.bytes.len() {
            let b = self.bytes[i];
            if b == b'"' {
                let token = &self.bytes[start..=i];
                self.pos = i + 1;
                return decode_json_string_token(token);
            }
            if b == b'\\' {
                if i + 1 >= self.bytes.len() {
                    return Err("truncated escape".to_string());
                }
                i += 2;
                continue;
            }
            if b < 0x20 {
                return Err("unescaped control character".to_string());
            }
            i += 1;
        }
        Err("unterminated string".to_string())
    }
    fn parse_string_val(&mut self) -> Result<JVal, String> {
        Ok(JVal::Str(self.parse_string_token()?))
    }
    fn parse_number(&mut self) -> Result<JVal, String> {
        let start = self.pos;
        if self.bytes[self.pos] == b'-' {
            if self.bytes[self.pos..].starts_with(b"-Infinity") {
                self.pos += 9;
                return Ok(JVal::Num(PValue::Float(f64::NEG_INFINITY)));
            }
            self.pos += 1;
            if self.pos >= self.bytes.len() {
                return Err("bad number".to_string());
            }
        }
        if !self.bytes[self.pos].is_ascii_digit() {
            return Err("bad number".to_string());
        }
        if self.bytes[self.pos] == b'0' {
            self.pos += 1;
        } else {
            while self.pos < self.bytes.len() && self.bytes[self.pos].is_ascii_digit() {
                self.pos += 1;
            }
        }
        if self.pos < self.bytes.len() && self.bytes[self.pos] == b'.' {
            self.pos += 1;
            if self.pos >= self.bytes.len() || !self.bytes[self.pos].is_ascii_digit() {
                return Err("bad number fraction".to_string());
            }
            while self.pos < self.bytes.len() && self.bytes[self.pos].is_ascii_digit() {
                self.pos += 1;
            }
        }
        if self.pos < self.bytes.len()
            && (self.bytes[self.pos] == b'e' || self.bytes[self.pos] == b'E')
        {
            self.pos += 1;
            if self.pos < self.bytes.len()
                && (self.bytes[self.pos] == b'+' || self.bytes[self.pos] == b'-')
            {
                self.pos += 1;
            }
            if self.pos >= self.bytes.len() || !self.bytes[self.pos].is_ascii_digit() {
                return Err("bad number exponent".to_string());
            }
            while self.pos < self.bytes.len() && self.bytes[self.pos].is_ascii_digit() {
                self.pos += 1;
            }
        }
        let text = std::str::from_utf8(&self.bytes[start..self.pos])
            .map_err(|_| "bad number".to_string())?;
        parse_number_value(text)
            .map(JVal::Num)
            .ok_or_else(|| "bad number".to_string())
    }
    fn parse_array(&mut self) -> Result<JVal, String> {
        self.pos += 1;
        self.ws();
        let mut items = Vec::new();
        if self.pos < self.bytes.len() && self.bytes[self.pos] == b']' {
            self.pos += 1;
            return Ok(JVal::Arr(items));
        }
        loop {
            items.push(self.parse_value()?);
            self.ws();
            if self.pos >= self.bytes.len() {
                return Err("unterminated array".to_string());
            }
            match self.bytes[self.pos] {
                b',' => {
                    self.pos += 1;
                }
                b']' => {
                    self.pos += 1;
                    return Ok(JVal::Arr(items));
                }
                _ => return Err("expected ',' or ']'".to_string()),
            }
        }
    }
    fn parse_object(&mut self) -> Result<JVal, String> {
        self.pos += 1;
        self.ws();
        let mut members: Vec<(String, JVal)> = Vec::new();
        if self.pos < self.bytes.len() && self.bytes[self.pos] == b'}' {
            self.pos += 1;
            return Ok(JVal::Obj(members));
        }
        loop {
            self.ws();
            let key = self.parse_string_token()?;
            self.ws();
            if self.pos >= self.bytes.len() || self.bytes[self.pos] != b':' {
                return Err("expected ':'".to_string());
            }
            self.pos += 1;
            let value = self.parse_value()?;
            if let Some(existing) = members.iter_mut().find(|(k, _)| *k == key) {
                existing.1 = value;
            } else {
                members.push((key, value));
            }
            self.ws();
            if self.pos >= self.bytes.len() {
                return Err("unterminated object".to_string());
            }
            match self.bytes[self.pos] {
                b',' => {
                    self.pos += 1;
                }
                b'}' => {
                    self.pos += 1;
                    return Ok(JVal::Obj(members));
                }
                _ => return Err("expected ',' or '}'".to_string()),
            }
        }
    }
}

fn parse_jsonl_value(bytes: &[u8]) -> Result<JVal, String> {
    let mut parser = LineParser::new(bytes);
    let value = parser.parse_value()?;
    parser.ws();
    if parser.pos != parser.bytes.len() {
        return Err("trailing data".to_string());
    }
    Ok(value)
}

fn visit_jsonl_value(acc: &mut SummaryAccumulator, value: &JVal, path: &str, depth: i64) {
    acc.note_depth(depth);
    match value {
        JVal::Obj(members) => {
            let keys: Vec<String> = members.iter().map(|(k, _)| k.clone()).collect();
            for k in &keys {
                acc.note_key(k);
            }
            acc.object_complete(path, &keys);
            for (k, v) in members {
                let child = if path.is_empty() {
                    k.clone()
                } else {
                    format!("{path}.{k}")
                };
                visit_jsonl_value(acc, v, &child, depth + 1);
            }
        }
        JVal::Arr(items) => {
            acc.array_complete(path, items.len() as i64);
            let elem_path = if path.is_empty() {
                "[]".to_string()
            } else {
                format!("{path}[]")
            };
            for v in items {
                visit_jsonl_value(acc, v, &elem_path, depth + 1);
            }
        }
        JVal::Bool(_) => acc.booleans += 1,
        JVal::Null => acc.nulls += 1,
        JVal::Num(v) => acc.number(path, v.clone()),
        JVal::Str(_) => acc.string(),
    }
}

fn trim_ascii_bytes(bytes: &[u8]) -> &[u8] {
    let mut start = 0usize;
    let mut end = bytes.len();
    while start < end && is_json_ws(bytes[start]) {
        start += 1;
    }
    while end > start && is_json_ws(bytes[end - 1]) {
        end -= 1;
    }
    &bytes[start..end]
}

pub fn summarize_jsonl_blocks(
    provider: &mut dyn FnMut() -> EsResult<Option<Vec<u8>>>,
    max_numeric_fields: usize,
    max_line_bytes: usize,
) -> EsResult<PValue> {
    let mut acc = SummaryAccumulator::new(max_numeric_fields);
    let mut buf: Vec<u8> = Vec::new();
    let mut process_line = |line: &[u8], acc: &mut SummaryAccumulator| -> EsResult<()> {
        let stripped = trim_ascii_bytes(line);
        if stripped.is_empty() {
            return Ok(());
        }
        let text = std::str::from_utf8(stripped).map_err(|e| {
            EvidenceStoreError::with_exit("json-stream-error", format!("bad JSONL line: {e}"), 1)
        })?;
        let value = parse_jsonl_value(text.as_bytes()).map_err(|e| {
            EvidenceStoreError::with_exit("json-stream-error", format!("bad JSONL line: {e}"), 1)
        })?;
        acc.records += 1;
        visit_jsonl_value(acc, &value, "", 1);
        Ok(())
    };
    while let Some(block) = provider()? {
        if block.is_empty() {
            continue;
        }
        buf.extend_from_slice(&block);
        loop {
            let Some(nl) = buf.iter().position(|b| *b == b'\n') else {
                break;
            };
            let line: Vec<u8> = buf.drain(..=nl).collect();
            let line = &line[..line.len() - 1];
            process_line(line, &mut acc)?;
        }
        if buf.len() > max_line_bytes {
            return err_exit(
                "token-too-large",
                format!("JSONL line exceeds {max_line_bytes} bytes"),
                1,
            );
        }
    }
    let tail = std::mem::take(&mut buf);
    process_line(&tail, &mut acc)?;
    Ok(acc.to_dict("jsonl"))
}

fn make_block_provider_file(path: &str) -> EsResult<impl FnMut() -> EsResult<Option<Vec<u8>>>> {
    let owned = path.to_string();
    let mut file = File::open(&owned).map_err(|e| {
        EvidenceStoreError::new("missing-input", format!("cannot open {owned}: {e}"))
    })?;
    Ok(move || {
        let mut block = vec![0u8; 1 << 16];
        let n = file.read(&mut block).map_err(|e| {
            EvidenceStoreError::new("io-error", format!("cannot read {owned}: {e}"))
        })?;
        if n == 0 {
            Ok(None)
        } else {
            block.truncate(n);
            Ok(Some(block))
        }
    })
}

struct StoreBlockState {
    store: PathBuf,
    manifest: Manifest,
    entry: Entry,
    chunk_idx: usize,
    current: Vec<u8>,
    offset: usize,
}

fn store_next_block(state: &mut StoreBlockState) -> EsResult<Option<Vec<u8>>> {
    loop {
        if state.offset < state.current.len() {
            let end = (state.offset + (1 << 16)).min(state.current.len());
            let block = state.current[state.offset..end].to_vec();
            state.offset = end;
            return Ok(Some(block));
        }
        if state.chunk_idx >= state.entry.chunks.len() {
            return Ok(None);
        }
        let digest = &state.entry.chunks[state.chunk_idx];
        let codec = &state.manifest.settings.codec;
        let obj = object_path(&state.store, digest, codec);
        if !obj.is_file() {
            return err_exit(
                "missing-object",
                format!("entry {}: missing object {digest}", state.entry.id),
                1,
            );
        }
        let stored = fs::read(&obj).map_err(|e| {
            EvidenceStoreError::with_exit(
                "missing-object",
                format!("cannot read {}: {e}", py_path_string(&obj)),
                1,
            )
        })?;
        let raw = decompress_bytes(&stored, codec)?;
        if sha256::hex(&raw) != *digest {
            return err_exit(
                "object-corrupt",
                format!(
                    "entry {}: object {digest} failed content digest",
                    state.entry.id
                ),
                1,
            );
        }
        let expected = state.entry.chunk_sizes[state.chunk_idx];
        if raw.len() as i64 != expected {
            return err_exit(
                "object-corrupt",
                format!(
                    "entry {}: object {digest} has {} bytes, expected {expected}",
                    state.entry.id,
                    raw.len()
                ),
                1,
            );
        }
        state.current = raw;
        state.offset = 0;
        state.chunk_idx += 1;
    }
}

pub fn analyze_source(
    path: Option<&str>,
    store: Option<&Path>,
    entry_id: Option<&str>,
    fmt: &str,
    max_input_bytes: i64,
    max_numeric_fields: usize,
) -> EsResult<PValue> {
    if path.is_none() == store.is_none() {
        return err(
            "bad-input",
            "analyze requires either a path or --store/--id",
        );
    }
    if store.is_some() && entry_id.is_none() {
        return err("bad-input", "--store requires --id");
    }
    let mut expected_sha: Option<String> = None;
    let mut expected_size: Option<i64> = None;
    let source_meta: PValue;
    let source_path_for_fmt: String;
    let mut store_loaded: Option<(PathBuf, Manifest, Entry)> = None;
    if let Some(p) = path {
        check_readable_path(Path::new(p))?;
        let meta = fs::symlink_metadata(p).map_err(|e| {
            EvidenceStoreError::new("missing-input", format!("cannot stat {p}: {e}"))
        })?;
        if meta.file_type().is_symlink() {
            return err("symlink-refused", format!("refusing symlink input: {p}"));
        }
        if !meta.file_type().is_file() {
            return err("not-a-file", format!("input is not a regular file: {p}"));
        }
        if meta.len() as i64 > max_input_bytes {
            return err(
                "oversized-input",
                format!(
                    "{p} is {} bytes, over max_input_bytes {max_input_bytes}",
                    meta.len()
                ),
            );
        }
        source_path_for_fmt = p.to_string();
        source_meta = PValue::obj(vec![
            ("path", PValue::Str(display_path(Path::new(p), None))),
            ("bytes", PValue::Int(meta.len() as i64)),
        ]);
    } else {
        let store_path = store.unwrap();
        let (manifest, _raw) = load_manifest(store_path, true)?.expect("required manifest");
        let entry = resolve_entry(&manifest, entry_id, None, None)?.clone();
        expected_sha = Some(entry.sha256.clone());
        expected_size = Some(entry.size);
        source_path_for_fmt = entry.source_path.clone();
        source_meta = PValue::obj(vec![
            ("store", PValue::Str(py_path_string(store_path))),
            ("id", PValue::Str(entry.id.clone())),
            ("path", PValue::Str(entry.source_path.clone())),
            ("bytes", PValue::Int(entry.size)),
            ("sha256", PValue::Str(entry.sha256.clone())),
        ]);
        store_loaded = Some((store_path.to_path_buf(), manifest, entry));
    }
    let resolved_fmt = if fmt == "auto" {
        let lower = source_path_for_fmt.to_ascii_lowercase();
        if lower.ends_with(".jsonl") || lower.ends_with(".ndjson") {
            "jsonl".to_string()
        } else {
            "json".to_string()
        }
    } else {
        fmt.to_string()
    };
    if resolved_fmt != "json" && resolved_fmt != "jsonl" {
        return err("bad-format", format!("unknown format: {fmt}"));
    }
    let mut hasher = Sha256::new();
    let mut byte_count: i64 = 0;
    let mut source_blocks: Box<dyn FnMut() -> EsResult<Option<Vec<u8>>>> = if let Some(p) = path {
        let mut provider = make_block_provider_file(p)?;
        Box::new(move || provider())
    } else {
        let (store_path, manifest, entry) = store_loaded.unwrap();
        let mut state = StoreBlockState {
            store: store_path,
            manifest,
            entry,
            chunk_idx: 0,
            current: Vec::new(),
            offset: 0,
        };
        Box::new(move || store_next_block(&mut state))
    };
    let mut hashing_blocks = || -> EsResult<Option<Vec<u8>>> {
        match source_blocks()? {
            Some(block) => {
                hasher.update(&block);
                byte_count += block.len() as i64;
                Ok(Some(block))
            }
            None => Ok(None),
        }
    };
    let mut summary = if resolved_fmt == "json" {
        let acc = SummaryAccumulator::new(max_numeric_fields);
        let mut parser = JsonStreamSummaryParser::new(acc);
        parser.run(&mut hashing_blocks)?
    } else {
        summarize_jsonl_blocks(&mut hashing_blocks, max_numeric_fields, 64 * 1024 * 1024)?
    };
    let final_sha = digest_hex(&hasher.finalize());
    if let (Some(exp_sha), Some(exp_size)) = (&expected_sha, expected_size) {
        if byte_count != exp_size || final_sha != *exp_sha {
            return err_exit(
                "integrity-failure",
                format!(
                    "streamed bytes for {} do not match manifest digest/size",
                    entry_id.unwrap_or("")
                ),
                1,
            );
        }
    }
    summary.set("source", source_meta);
    summary.set("bytes_read", PValue::Int(byte_count));
    summary.set("source_sha256", PValue::Str(final_sha));
    Ok(summary)
}

// ---------------------------------------------------------------------------
// CLI
// ---------------------------------------------------------------------------

fn print_json_pretty(value: &PValue) {
    println!("{}", value.dumps_pretty(2, true, false));
}

fn py_bool(b: bool) -> &'static str {
    if b {
        "True"
    } else {
        "False"
    }
}

struct CliSpec {
    value: &'static [&'static str],
    multi: &'static [&'static str],
    flags: &'static [&'static str],
}

fn parse_cli(
    argv: &[String],
) -> Result<
    (
        String,
        Vec<String>,
        HashMap<String, Vec<String>>,
        HashSet<String>,
    ),
    String,
> {
    if argv.is_empty() {
        return Err("the following arguments are required: command".to_string());
    }
    let command = argv[0].clone();
    let spec = match command.as_str() {
        "pack" => CliSpec {
            value: &[
                "--id",
                "--workload",
                "--kind",
                "--codec",
                "--level",
                "--chunk-min",
                "--chunk-avg-bits",
                "--chunk-max",
                "--max-input-bytes",
                "--max-store-file-bytes",
            ],
            multi: &["--ref"],
            flags: &[],
        },
        "get" => CliSpec {
            value: &["--id", "--sha256", "--path", "--out", "--max-output-bytes"],
            multi: &[],
            flags: &["--force", "--allow-large-output"],
        },
        "verify" => CliSpec {
            value: &["--max-store-file-bytes"],
            multi: &["--id"],
            flags: &["--strict-orphans"],
        },
        "stats" => CliSpec {
            value: &["--max-store-file-bytes"],
            multi: &[],
            flags: &["--entries"],
        },
        "index" => CliSpec {
            value: &["--out", "--max-store-file-bytes"],
            multi: &[],
            flags: &[],
        },
        "lookup" => CliSpec {
            value: &[
                "--id",
                "--sha256",
                "--path",
                "--workload",
                "--ref",
                "--chunk-digest",
                "--digest",
            ],
            multi: &[],
            flags: &[],
        },
        "analyze" | "stream-summary" => CliSpec {
            value: &[
                "--store",
                "--id",
                "--format",
                "--max-input-bytes",
                "--max-numeric-fields",
            ],
            multi: &[],
            flags: &[],
        },
        other => return Err(format!("invalid choice: {other}")),
    };
    let mut positionals: Vec<String> = Vec::new();
    let mut values: HashMap<String, Vec<String>> = HashMap::new();
    let mut flags: HashSet<String> = HashSet::new();
    let mut i = 1usize;
    while i < argv.len() {
        let arg = argv[i].clone();
        if arg == "--" {
            i += 1;
            while i < argv.len() {
                positionals.push(argv[i].clone());
                i += 1;
            }
            break;
        }
        if arg.starts_with("--") {
            let (name, inline) = match arg.split_once('=') {
                Some((n, v)) => (n.to_string(), Some(v.to_string())),
                None => (arg.clone(), None),
            };
            if spec.flags.contains(&name.as_str()) {
                if inline.is_some() {
                    return Err(format!("argument {name}: ignored explicit argument"));
                }
                flags.insert(name);
            } else if spec.value.contains(&name.as_str()) || spec.multi.contains(&name.as_str()) {
                let value = if let Some(v) = inline {
                    v
                } else {
                    i += 1;
                    if i >= argv.len() {
                        return Err(format!("argument {name}: expected one argument"));
                    }
                    argv[i].clone()
                };
                values.entry(name).or_default().push(value);
            } else {
                return Err(format!("unrecognized arguments: {arg}"));
            }
        } else if arg == "-h" || arg == "--help" {
            return Err("help".to_string());
        } else if arg.starts_with('-') && arg != "-" {
            return Err(format!("unrecognized arguments: {arg}"));
        } else {
            positionals.push(arg);
        }
        i += 1;
    }
    Ok((command, positionals, values, flags))
}

fn get_one(values: &HashMap<String, Vec<String>>, name: &str) -> Option<String> {
    values.get(name).and_then(|v| v.last().cloned())
}

pub fn run(argv: &[String]) -> i32 {
    let parsed = match parse_cli(argv) {
        Ok(p) => p,
        Err(err) => {
            if err == "help" {
                println!("usage: evidence_store <pack|get|verify|stats|index|lookup|analyze> ...");
                return 0;
            }
            eprintln!("evidence_store: error: {err}");
            return 2;
        }
    };
    let (command, positionals, values, flags) = parsed;
    let result: EsResult<i32> = (|| match command.as_str() {
        "pack" => {
            if positionals.len() < 2 {
                return err("bad-input", "pack requires a store and at least one path");
            }
            let store = Path::new(&positionals[0]);
            let paths = positionals[1..].to_vec();
            let ids = get_one(&values, "--id").map(|id| vec![id]);
            let refs = values.get("--ref").cloned().unwrap_or_default();
            let codec = get_one(&values, "--codec");
            if let Some(c) = &codec {
                if default_level(c).is_none() {
                    return err("unknown-codec", format!("unknown codec: {c}"));
                }
            }
            let level = match get_one(&values, "--level") {
                Some(v) => Some(v.trim().parse::<i64>().map_err(|_| {
                    EvidenceStoreError::new("bad-input", format!("invalid int value: {v}"))
                })?),
                None => None,
            };
            let chunk_min = match get_one(&values, "--chunk-min") {
                Some(v) => Some(v.trim().parse::<i64>().map_err(|_| {
                    EvidenceStoreError::new("bad-input", format!("invalid int value: {v}"))
                })?),
                None => None,
            };
            let chunk_avg_bits = match get_one(&values, "--chunk-avg-bits") {
                Some(v) => Some(v.trim().parse::<i64>().map_err(|_| {
                    EvidenceStoreError::new("bad-input", format!("invalid int value: {v}"))
                })?),
                None => None,
            };
            let chunk_max = match get_one(&values, "--chunk-max") {
                Some(v) => Some(v.trim().parse::<i64>().map_err(|_| {
                    EvidenceStoreError::new("bad-input", format!("invalid int value: {v}"))
                })?),
                None => None,
            };
            let max_input_bytes = match get_one(&values, "--max-input-bytes") {
                Some(v) => v.trim().parse::<i64>().map_err(|_| {
                    EvidenceStoreError::new("bad-input", format!("invalid int value: {v}"))
                })?,
                None => DEFAULT_MAX_INPUT_BYTES,
            };
            let max_store_file_bytes = match get_one(&values, "--max-store-file-bytes") {
                Some(v) => v.trim().parse::<usize>().map_err(|_| {
                    EvidenceStoreError::new("bad-input", format!("invalid int value: {v}"))
                })?,
                None => MAX_COMMITTED_BLOB_BYTES,
            };
            let workload = get_one(&values, "--workload");
            let kind = get_one(&values, "--kind");
            let result = pack_paths(
                store,
                &paths,
                ids.as_deref(),
                workload.as_deref(),
                kind.as_deref(),
                &refs,
                codec.as_deref(),
                level,
                chunk_min,
                chunk_avg_bits,
                chunk_max,
                max_input_bytes,
                max_store_file_bytes,
            )?;
            if let Some(items) = result.get("results").and_then(PValue::as_arr) {
                for item in items {
                    println!(
                        "{} {} bytes={} chunks={} sha256={}",
                        item.get_str("status").unwrap_or(""),
                        item.get_str("id").unwrap_or(""),
                        item.get_i64("bytes").unwrap_or(0),
                        item.get_i64("chunks").unwrap_or(0),
                        item.get_str("sha256").unwrap_or("")
                    );
                }
            }
            println!(
                "manifest_sha256={} manifest_bytes={} entries={} changed={}",
                result.get_str("manifest_sha256").unwrap_or(""),
                result.get_i64("manifest_bytes").unwrap_or(0),
                result.get_i64("entries").unwrap_or(0),
                py_bool(result.get_bool("manifest_changed").unwrap_or(false))
            );
            Ok(0)
        }
        "get" => {
            if positionals.len() != 1 {
                return err("bad-input", "get requires exactly one store positional");
            }
            let out = get_one(&values, "--out").ok_or_else(|| {
                EvidenceStoreError::new("bad-input", "the following arguments are required: --out")
            })?;
            let entry_id = get_one(&values, "--id");
            let sha256_req = get_one(&values, "--sha256");
            let path = get_one(&values, "--path");
            let force = flags.contains("--force");
            let allow_large = flags.contains("--allow-large-output");
            let max_output_bytes = match get_one(&values, "--max-output-bytes") {
                Some(v) => v.trim().parse::<usize>().map_err(|_| {
                    EvidenceStoreError::new("bad-input", format!("invalid int value: {v}"))
                })?,
                None => MAX_COMMITTED_BLOB_BYTES,
            };
            let result = get_entry(
                Path::new(&positionals[0]),
                &out,
                entry_id.as_deref(),
                sha256_req.as_deref(),
                path.as_deref(),
                force,
                allow_large,
                max_output_bytes,
            )?;
            println!(
                "restored {} bytes={} sha256={} out={}",
                result.get_str("id").unwrap_or(""),
                result.get_i64("bytes").unwrap_or(0),
                result.get_str("sha256").unwrap_or(""),
                result.get_str("out").unwrap_or("")
            );
            Ok(0)
        }
        "verify" => {
            if positionals.len() != 1 {
                return err("bad-input", "verify requires exactly one store positional");
            }
            let ids = values.get("--id").cloned();
            let strict = flags.contains("--strict-orphans");
            let max_store = match get_one(&values, "--max-store-file-bytes") {
                Some(v) => v.trim().parse::<usize>().map_err(|_| {
                    EvidenceStoreError::new("bad-input", format!("invalid int value: {v}"))
                })?,
                None => MAX_COMMITTED_BLOB_BYTES,
            };
            let report = verify_store(
                Path::new(&positionals[0]),
                ids.as_deref(),
                strict,
                max_store,
            )?;
            if let Some(entries) = report.get("entries").and_then(PValue::as_arr) {
                for item in entries {
                    println!(
                        "{} {} bytes={} chunks={} sha256={}",
                        if item.get_bool("ok").unwrap_or(false) {
                            "ok"
                        } else {
                            "FAIL"
                        },
                        item.get_str("id").unwrap_or(""),
                        item.get_i64("bytes").unwrap_or(0),
                        item.get_i64("chunks").unwrap_or(0),
                        item.get_str("sha256").unwrap_or("")
                    );
                }
            }
            if let Some(errors) = report.get("errors").and_then(PValue::as_arr) {
                for e in errors {
                    eprintln!(
                        "ERROR {}: {}",
                        e.get_str("code").unwrap_or(""),
                        e.get_str("message").unwrap_or("")
                    );
                }
            }
            let error_count = report
                .get("errors")
                .and_then(PValue::as_arr)
                .map(|a| a.len())
                .unwrap_or(0);
            println!(
                    "verify ok={} entries={} objects={} bytes={} orphans={} errors={} manifest_sha256={}",
                    py_bool(report.get_bool("ok").unwrap_or(false)),
                    report.get_i64("entries_checked").unwrap_or(0),
                    report.get_i64("objects_checked").unwrap_or(0),
                    report.get_i64("bytes_checked").unwrap_or(0),
                    report.get_i64("orphans").unwrap_or(0),
                    error_count,
                    report.get_str("manifest_sha256").unwrap_or("")
                );
            Ok(if report.get_bool("ok").unwrap_or(false) {
                0
            } else {
                1
            })
        }
        "stats" => {
            if positionals.len() != 1 {
                return err("bad-input", "stats requires exactly one store positional");
            }
            let include_entries = flags.contains("--entries");
            let max_store = match get_one(&values, "--max-store-file-bytes") {
                Some(v) => v.trim().parse::<usize>().map_err(|_| {
                    EvidenceStoreError::new("bad-input", format!("invalid int value: {v}"))
                })?,
                None => MAX_COMMITTED_BLOB_BYTES,
            };
            let result = stats_store(Path::new(&positionals[0]), include_entries, max_store)?;
            print_json_pretty(&result);
            Ok(0)
        }
        "index" => {
            if positionals.len() != 1 {
                return err("bad-input", "index requires exactly one store positional");
            }
            let out = get_one(&values, "--out");
            let max_store = match get_one(&values, "--max-store-file-bytes") {
                Some(v) => v.trim().parse::<usize>().map_err(|_| {
                    EvidenceStoreError::new("bad-input", format!("invalid int value: {v}"))
                })?,
                None => MAX_COMMITTED_BLOB_BYTES,
            };
            let result = build_index(
                Path::new(&positionals[0]),
                out.as_deref().map(Path::new),
                max_store,
            )?;
            println!(
                "index path={} bytes={} entries={} manifest_sha256={}",
                result.get_str("index").unwrap_or(""),
                result.get_i64("index_bytes").unwrap_or(0),
                result.get_i64("entries").unwrap_or(0),
                result.get_str("manifest_sha256").unwrap_or("")
            );
            Ok(0)
        }
        "lookup" => {
            if positionals.len() != 1 {
                return err("bad-input", "lookup requires exactly one store positional");
            }
            let entry_id = get_one(&values, "--id");
            let sha256_req = get_one(&values, "--sha256");
            let path = get_one(&values, "--path");
            let workload = get_one(&values, "--workload");
            let ref_name = get_one(&values, "--ref");
            let chunk_digest = get_one(&values, "--chunk-digest");
            let digest = get_one(&values, "--digest");
            let result = lookup_index(
                Path::new(&positionals[0]),
                entry_id.as_deref(),
                sha256_req.as_deref(),
                path.as_deref(),
                workload.as_deref(),
                ref_name.as_deref(),
                chunk_digest.as_deref(),
                digest.as_deref(),
            )?;
            print_json_pretty(&result);
            let has_results = result
                .get("results")
                .and_then(PValue::as_arr)
                .map(|a| !a.is_empty())
                .unwrap_or(false);
            Ok(if has_results { 0 } else { 1 })
        }
        "analyze" | "stream-summary" => {
            if positionals.len() > 1 {
                return err("bad-input", "analyze accepts at most one path");
            }
            let path = positionals.first().cloned();
            let store = get_one(&values, "--store");
            let entry_id = get_one(&values, "--id");
            let fmt = get_one(&values, "--format").unwrap_or_else(|| "auto".to_string());
            if !matches!(fmt.as_str(), "auto" | "json" | "jsonl") {
                return err("bad-format", format!("invalid choice: {fmt}"));
            }
            let max_input_bytes = match get_one(&values, "--max-input-bytes") {
                Some(v) => v.trim().parse::<i64>().map_err(|_| {
                    EvidenceStoreError::new("bad-input", format!("invalid int value: {v}"))
                })?,
                None => DEFAULT_MAX_INPUT_BYTES,
            };
            let max_numeric_fields = match get_one(&values, "--max-numeric-fields") {
                Some(v) => v.trim().parse::<usize>().map_err(|_| {
                    EvidenceStoreError::new("bad-input", format!("invalid int value: {v}"))
                })?,
                None => 4096,
            };
            let result = analyze_source(
                path.as_deref(),
                store.as_deref().map(Path::new),
                entry_id.as_deref(),
                &fmt,
                max_input_bytes,
                max_numeric_fields,
            )?;
            print_json_pretty(&result);
            Ok(0)
        }
        _ => Ok(2),
    })();
    match result {
        Ok(code) => code,
        Err(e) => {
            eprintln!("evidence_store: {}: {}", e.code, e.message);
            e.exit_code
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn forbidden_and_protected_path_policy() {
        let root = Path::new("/repo");
        assert!(is_forbidden_path(
            Path::new("/repo/.bench/ml_files/a"),
            Some(root)
        ));
        assert!(is_forbidden_path(
            Path::new("/repo/.bench/s2n-bignum/job/proofs/p.correct"),
            Some(root)
        ));
        assert!(is_forbidden_path(
            Path::new("/repo/.bench/toplevel-thms/foo.ml"),
            Some(root)
        ));
        assert!(is_forbidden_path(
            Path::new("/repo/research/axis-a/proof-consultations.jsonl"),
            Some(root)
        ));
        assert!(!is_forbidden_path(
            Path::new("/repo/research/receipts/a.json"),
            Some(root)
        ));
        assert!(is_protected_write_path(
            Path::new("/repo/research/axis-a/ledger.csv"),
            Some(root)
        ));
        assert!(is_protected_write_path(
            Path::new("/repo/research/receipts/a.ots"),
            Some(root)
        ));
        assert!(is_protected_write_path(
            Path::new("/repo/research/sealed/frozen.json"),
            Some(root)
        ));
    }

    #[test]
    fn gear_chunker_is_deterministic_and_bounded() {
        let mut chunker = GearChunker::new(512, 9, 2048).unwrap();
        let data: Vec<u8> = (0..50000u32).map(|i| (i * 7 + 3) as u8).collect();
        let mut chunks = Vec::new();
        chunker.feed(&data, &mut chunks);
        if let Some(tail) = chunker.finish() {
            chunks.push(tail);
        }
        assert!(chunks.len() > 1);
        assert!(chunks.iter().all(|c| c.len() <= 2048));
        assert_eq!(chunks.iter().map(|c| c.len()).sum::<usize>(), data.len());
        let mut chunker2 = GearChunker::new(512, 9, 2048).unwrap();
        let mut chunks2 = Vec::new();
        for block in data.chunks(37) {
            chunker2.feed(block, &mut chunks2);
        }
        if let Some(tail) = chunker2.finish() {
            chunks2.push(tail);
        }
        assert_eq!(chunks, chunks2);
    }

    #[test]
    fn streaming_parser_chunk_boundary_invariant() {
        let data =
            br#"{"schema":"x","rows":[{"a":1,"b":0.5,"flag":true,"none":null,"s":"v"}],"arr":[]}"#;
        let run = |block_size: usize| -> PValue {
            let mut pos = 0usize;
            let mut provider = || -> EsResult<Option<Vec<u8>>> {
                if pos >= data.len() {
                    return Ok(None);
                }
                let end = (pos + block_size).min(data.len());
                let block = data[pos..end].to_vec();
                pos = end;
                Ok(Some(block))
            };
            let acc = SummaryAccumulator::new(4096);
            let mut parser = JsonStreamSummaryParser::new(acc);
            parser.run(&mut provider).unwrap()
        };
        let base = run(data.len());
        for bs in [1usize, 2, 3, 7, 17] {
            let other = run(bs);
            assert_eq!(base, other);
        }
        assert_eq!(base.get("counts").unwrap().get_i64("objects"), Some(2));
        assert_eq!(base.get("counts").unwrap().get_i64("arrays"), Some(2));
    }

    fn provider_from_blocks(mut blocks: Vec<Vec<u8>>) -> impl FnMut() -> EsResult<Option<Vec<u8>>> {
        let mut index = 0usize;
        move || {
            if index >= blocks.len() {
                Ok(None)
            } else {
                let block = blocks[index].clone();
                index += 1;
                Ok(Some(block))
            }
        }
    }

    #[test]
    fn streaming_non_finite_and_bad_json_rejections() {
        let data = b"{\"a\":1,\"inf\":Infinity,\"ninf\":-Infinity,\"nan\":NaN,\"arr\":[1,2]}";
        let blocks: Vec<Vec<u8>> = data.chunks(2).map(|c| c.to_vec()).collect();
        let mut provider = provider_from_blocks(blocks);
        let acc = SummaryAccumulator::new(4096);
        let mut parser = JsonStreamSummaryParser::new(acc);
        let summary = parser.run(&mut provider).unwrap();
        assert_eq!(
            summary.get("counts").unwrap().get_i64("non_finite_numbers"),
            Some(3)
        );
        let inf = summary.get("numeric_fields").unwrap().get("inf").unwrap();
        assert!(matches!(inf.get("max"), Some(PValue::Null)));
        assert_eq!(inf.get_i64("non_finite"), Some(1));
        assert_eq!(
            summary
                .get("numeric_fields")
                .unwrap()
                .get("a")
                .unwrap()
                .get_i64("max"),
            Some(1)
        );
        assert_eq!(
            summary
                .get("array_stats")
                .unwrap()
                .get("arr")
                .unwrap()
                .get_i64("total_elements"),
            Some(2)
        );
        for bad in [
            b"{\"a\":}".as_slice(),
            b"{\"a\":1,}".as_slice(),
            b"[1,]".as_slice(),
            b"{\"a\":1".as_slice(),
            b"garbage".as_slice(),
        ] {
            let mut provider = provider_from_blocks(vec![bad.to_vec()]);
            let acc = SummaryAccumulator::new(4096);
            let mut parser = JsonStreamSummaryParser::new(acc);
            let error = parser.run(&mut provider).unwrap_err();
            assert_eq!(error.code, "json-stream-error");
        }
    }

    #[test]
    fn streaming_jsonl_blocks_shape() {
        let lines = b"{\"elapsed_s\": 0.0, \"memory_current_bytes\": 10, \"memory_peak_bytes\": 10}\n{\"elapsed_s\": 1.0, \"memory_current_bytes\": 30, \"memory_peak_bytes\": 50}\n\n{\"elapsed_s\": 2.0, \"memory_current_bytes\": 20, \"memory_peak_bytes\": 60}\n";
        let blocks: Vec<Vec<u8>> = lines.chunks(7).map(|c| c.to_vec()).collect();
        let mut provider = provider_from_blocks(blocks);
        let summary = summarize_jsonl_blocks(&mut provider, 4096, 64 * 1024 * 1024).unwrap();
        assert_eq!(summary.get_str("format"), Some("jsonl"));
        assert_eq!(summary.get_i64("records"), Some(3));
        assert_eq!(summary.get("counts").unwrap().get_i64("objects"), Some(3));
        let peak = summary
            .get("numeric_fields")
            .unwrap()
            .get("memory_peak_bytes")
            .unwrap();
        assert_eq!(peak.get_i64("max"), Some(60));
        assert_eq!(peak.get_i64("min"), Some(10));
        assert_eq!(peak.get_i64("count"), Some(3));
        assert_eq!(
            summary
                .get("numeric_fields")
                .unwrap()
                .get("elapsed_s")
                .unwrap()
                .get_f64("last"),
            Some(2.0)
        );
        assert_eq!(
            summary.get("peak_metrics").unwrap().as_arr().unwrap()[0].get_i64("max"),
            Some(60)
        );
        let mut bad_provider = provider_from_blocks(vec![b"not json\n".to_vec()]);
        let error = summarize_jsonl_blocks(&mut bad_provider, 4096, 64 * 1024 * 1024).unwrap_err();
        assert_eq!(error.code, "json-stream-error");
    }
}
