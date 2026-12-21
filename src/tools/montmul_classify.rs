//! Native port of the XCII.694 / XCII.712 production Montgomery-row
//! classifiers (T11.131.7h). Reads only public queries/objects, committed
//! ledgers and development-corpus witnesses. No Python runtime is used.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use crate::tools::csv;
use crate::tools::experiment_identity::{repo_root, resolve_path};
use crate::tools::measurement_regex::Regex;
use crate::tools::measurement_util::py_round;
use crate::tools::py_json::{self, ParseOptions, J};
use crate::tools::sha256;

pub const SCOPE_OPS: [&str; 4] = ["amontmul", "amontsqr", "montmul", "montsqr"];
pub const DEV_WIDTHS: [i64; 6] = [4, 5, 6, 7, 8, 9];
pub const HELD_OUT_MARKERS: [&str; 4] = ["25519", "secp256k1", "p256k1", "sm2"];
pub const CSV_COLUMNS: [&str; 19] = [
    "task",
    "arch",
    "routine",
    "op",
    "family",
    "object",
    "query_shape_class",
    "decoded_plan_present",
    "decoded_idiom",
    "decoded_op",
    "decoded_almost",
    "decoded_limbs",
    "decoder_candidate",
    "refusal_class",
    "refusal_token",
    "refusal_message",
    "dev_shape_match",
    "same_shape_kernel_constructor",
    "witness_reason",
];

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Variant {
    Xcii694,
    Xcii712,
}

impl Variant {
    pub fn experiment(self) -> &'static str {
        match self {
            Variant::Xcii694 => "XCII.694",
            Variant::Xcii712 => "XCII.712",
        }
    }
    pub fn schema(self) -> &'static str {
        match self {
            Variant::Xcii694 => "tekmerion.montmul-production-classification/v1",
            Variant::Xcii712 => "tekmerion.montmul-production-classification/v2",
        }
    }
    pub fn base_commit(self) -> &'static str {
        match self {
            Variant::Xcii694 => "a600674d6c0c576d78507c83985232f2ea438f70",
            Variant::Xcii712 => "b1d21bc6c0452f080d7584066c2eafa5b0a02a87",
        }
    }
    pub fn scratch_rel(self) -> &'static str {
        match self {
            Variant::Xcii694 => ".bench/xcii694",
            Variant::Xcii712 => ".bench/xcii712/classification",
        }
    }
    pub fn outcome(self) -> &'static str {
        match self {
            Variant::Xcii694 => "B",
            Variant::Xcii712 => "C",
        }
    }
    pub fn outcome_summary(self) -> &'static str {
        match self {
            Variant::Xcii694 => {
                "No unsupported production Montgomery row matches the width-general dev-corpus constructor or is within a modest general extension; every row refuses with a named relation/shape gap. No source code, coverage cell, or admission was changed."
            }
            Variant::Xcii712 => {
                "Generic typed NatAMontSqr is implemented for the fixed-width almost-Montgomery square congruence; 4 ARM/x86 `_alt` word-carry rows now emit (1 development kernel check, not admission), 8 ARM non-`_alt` rows refuse as almost-Karatsuba and 2 x86 non-`_alt` rows as x86-almost-unregistered; the other 66 rows are unchanged in refusal. No coverage cell or admission was changed."
            }
        }
    }
    pub fn search_note(self) -> &'static str {
        match self {
            Variant::Xcii694 => {
                "No unsupported production row decodes to the dev synthetic layout or its constant-modulus family; the only non-none decoded plan among the 80 rows is KaratsubaProduct (12 rows), which the dev schoolbook product decomposition does not cover."
            }
            Variant::Xcii712 => {
                "No unsupported production row decodes to the dev synthetic layout or its constant-modulus family.  Among the 80 rows the decoded plans are KaratsubaProduct (12 rows, still refused/cheated or almost-unregistered) and WordCarry almost squares (4 `_alt` rows, now emitted by the generic NatAMontSqr route); the dev schoolbook constructor covers neither."
            }
        }
    }
    pub fn v2(self) -> bool {
        matches!(self, Variant::Xcii712)
    }
}

pub struct Paths {
    pub root: PathBuf,
    pub coverage: PathBuf,
    pub bindings: PathBuf,
    pub problems: PathBuf,
    pub pub_dir: PathBuf,
    pub allowlist: PathBuf,
    pub observations: PathBuf,
    pub dev_manifest: PathBuf,
    pub dev_receipts: BTreeMap<i64, PathBuf>,
    pub emitters: BTreeMap<String, PathBuf>,
    pub json_out: PathBuf,
    pub csv_out: PathBuf,
    pub query_dir: PathBuf,
    pub answer_dir: PathBuf,
}

impl Paths {
    pub fn for_variant(root: &Path, variant: Variant) -> Self {
        let root = root.to_path_buf();
        let mut dev_receipts = BTreeMap::new();
        let r637 = root.join("research/receipts/xcii637-montmul-top-carry.md");
        let r638 = root.join("research/receipts/xcii638-montmul-width9.md");
        for n in DEV_WIDTHS {
            dev_receipts.insert(n, if n == 9 { r638.clone() } else { r637.clone() });
        }
        let mut emitters = BTreeMap::new();
        emitters.insert("arm".to_string(), root.join("target/release/emit"));
        emitters.insert("x86".to_string(), root.join("target/release/emit_x86"));
        let exp_dir = root.join(format!(
            "research/experiments/{}",
            variant.experiment().to_lowercase()
        ));
        let scratch = root.join(variant.scratch_rel());
        Paths {
            coverage: root.join("research/axis-a/coverage.csv"),
            bindings: root.join("research/axis-a/artifact-bindings.csv"),
            problems: root.join(".bench/problems.json"),
            pub_dir: root.join(".bench/s2n-bignum"),
            allowlist: root.join("research/axis-a/disclosed-development-allowlist.json"),
            observations: root.join("research/axis-a/observations"),
            dev_manifest: root.join("research/dev-corpus/mont/manifest.json"),
            dev_receipts,
            emitters,
            json_out: exp_dir.join("classification.json"),
            csv_out: exp_dir.join("classification.csv"),
            query_dir: scratch.join("queries"),
            answer_dir: scratch.join("answers"),
            root,
        }
    }
}

pub fn proof_path_forbidden(text: &str) -> bool {
    let normalized = text.replace('\\', "/");
    normalized.contains("/proofs/")
        || normalized.ends_with(".ml")
        || normalized.contains("/.bench/ml_files")
        || normalized.starts_with(".bench/ml_files")
        || normalized.contains("/s2n-bignum-bench/")
        || normalized.starts_with(".bench/s2n-bignum-bench/")
}

fn guard_path(path: &Path) -> Result<(), String> {
    let text = path.to_string_lossy();
    if proof_path_forbidden(&text) {
        return Err(format!(
            "classify_montmul_rows: forbidden proof path open: {text}"
        ));
    }
    Ok(())
}

fn sha256_bytes(data: &[u8]) -> String {
    sha256::hex(data)
}

fn sha256_file(path: &Path) -> Result<String, String> {
    guard_path(path)?;
    sha256::hex_file(path)
}

fn rel(root: &Path, path: &Path) -> String {
    // Python `path.relative_to(ROOT)`: ROOT and inputs are constructed lexically.
    let text = path.to_string_lossy().replace('\\', "/");
    let root_text = root.to_string_lossy().replace('\\', "/");
    if let Some(rest) = text.strip_prefix(&root_text) {
        let rest = rest.trim_start_matches('/');
        if !rest.is_empty() {
            return rest.to_string();
        }
    }
    text
}

fn read_text(path: &Path) -> Result<String, String> {
    guard_path(path)?;
    fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))
}

fn read_json(path: &Path) -> Result<J, String> {
    let text = read_text(path)?;
    py_json::parse(&text, ParseOptions::relaxed()).map_err(|e| format!("{}: {e:?}", path.display()))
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

fn j_opt_str(value: Option<String>) -> J {
    value.map(J::str).unwrap_or(J::Null)
}

// ---------------------------------------------------------------------------
// Static query shape classification
// ---------------------------------------------------------------------------

fn compile(pattern: &str) -> Result<Regex, String> {
    Regex::new(pattern)
}

pub fn parse_query_form(query: &str) -> Result<J, String> {
    let flat = query.split_whitespace().collect::<Vec<_>>().join(" ");
    let variable_re = compile(r"\bval\s+k\b")?;
    let almost_re = compile(r"bignum_from_memory\s*\([^)]*\)\s*s\s*==")?;
    let limbs_re = compile(r"bignum_from_memory\s*\(\s*z\s*,\s*(\d+)\s*\)")?;
    let modulus_re = compile(r"inverse_mod\s+([A-Za-z0-9_]+)\s*\(")?;
    let exponent_re = compile(r"inverse_mod\s+[A-Za-z0-9_]+\s*\(\s*2\s+EXP\s+(\d+)\s*\)")?;
    let sqr_re = compile(r"inverse_mod.*?\*\s*[A-Za-z0-9_]+\s+EXP\s+2")?;
    let mul_re = compile(r"inverse_mod.*?\*\s*[A-Za-z0-9_]+\s*\*\s*[A-Za-z0-9_]+")?;
    let variable = variable_re.find(&flat).is_some();
    let almost = almost_re.find(&flat).is_some();
    let limbs = limbs_re
        .find(&flat)
        .and_then(|m| m.group(&flat, 1))
        .and_then(|s| s.parse::<i64>().ok());
    let modulus = modulus_re
        .find(&flat)
        .and_then(|m| m.group(&flat, 1))
        .map(|s| s.to_string());
    let exponent_bits = exponent_re
        .find(&flat)
        .and_then(|m| m.group(&flat, 1))
        .and_then(|s| s.parse::<i64>().ok());
    let operation = if sqr_re.find(&flat).is_some() {
        "sqr"
    } else if mul_re.find(&flat).is_some() {
        "mul"
    } else {
        "unknown"
    };
    let domain = if variable {
        "variable_length"
    } else {
        "fixed_width"
    };
    let family = match (operation, almost) {
        ("mul", false) => "mont_mul_reduced",
        ("mul", true) => "mont_mul_almost",
        ("sqr", false) => "mont_sqr_reduced",
        ("sqr", true) => "mont_sqr_almost",
        ("unknown", false) => "mont_unknown_reduced",
        ("unknown", true) => "mont_unknown_almost",
        _ => "mont_unknown_reduced",
    };
    let limbs_j = if variable {
        J::Null
    } else {
        limbs.map(J::int).unwrap_or(J::Null)
    };
    let limbs_expr = if variable {
        J::str("val k")
    } else {
        limbs.map(|v| J::str(v.to_string())).unwrap_or(J::Null)
    };
    Ok(J::obj(vec![
        ("domain", J::str(domain)),
        ("variable_length", J::bool(variable)),
        ("limbs", limbs_j),
        ("limbs_expr", limbs_expr),
        ("modulus_symbol", modulus.map(J::str).unwrap_or(J::Null)),
        (
            "exponent_bits",
            exponent_bits.map(J::int).unwrap_or(J::Null),
        ),
        ("almost", J::bool(almost)),
        ("operation", J::str(operation)),
        ("query_shape_class", J::str(format!("{domain}_{family}"))),
    ]))
}

// ---------------------------------------------------------------------------
// Inputs and object resolution
// ---------------------------------------------------------------------------

fn parse_csv_dicts(text: &str) -> Result<Vec<BTreeMap<String, String>>, String> {
    csv::parse_dicts(text)
}

pub fn load_bindings(paths: &Paths) -> Result<BTreeMap<String, String>, String> {
    let mut found = BTreeMap::new();
    if !paths.bindings.is_file() {
        return Ok(found);
    }
    let text = read_text(&paths.bindings)?;
    for row in parse_csv_dicts(&text)? {
        let task = row.get("task").map(|s| s.trim()).unwrap_or("");
        let object_path = row.get("object_path").map(|s| s.trim()).unwrap_or("");
        if !task.is_empty() && !object_path.is_empty() {
            found.insert(task.to_string(), object_path.to_string());
        }
    }
    Ok(found)
}

fn walk_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    let mut paths: Vec<PathBuf> = entries.flatten().map(|e| e.path()).collect();
    paths.sort();
    for path in paths {
        let forbidden_dir = path
            .components()
            .any(|c| c.as_os_str() == "proofs");
        if path.is_dir() {
            if forbidden_dir {
                continue;
            }
            walk_files(&path, out);
        } else if path.is_file() {
            let text = path.to_string_lossy().replace('\\', "/");
            let forbidden_file = forbidden_dir
                || text.contains("/.bench/ml_files")
                || text.starts_with(".bench/ml_files")
                || text.contains("/s2n-bignum-bench/")
                || text.starts_with(".bench/s2n-bignum-bench/");
            if !forbidden_file {
                out.push(path);
            }
        }
    }
}

fn matches_glob_pattern(path: &Path, base: &Path, pattern: &[String]) -> bool {
    let Ok(rel_path) = path.strip_prefix(base) else {
        return false;
    };
    let components: Vec<String> = rel_path
        .components()
        .map(|c| c.as_os_str().to_string_lossy().into_owned())
        .collect();
    fn match_parts(pat: &[String], comps: &[String]) -> bool {
        match (pat.first(), comps.first()) {
            (None, None) => true,
            (None, Some(_)) => false,
            (Some(p), _) if p == "**" => {
                if match_parts(&pat[1..], comps) {
                    return true;
                }
                if !comps.is_empty() && match_parts(pat, &comps[1..]) {
                    return true;
                }
                false
            }
            (Some(p), Some(c)) => p == c && match_parts(&pat[1..], &comps[1..]),
            (Some(_), None) => false,
        }
    }
    match_parts(pattern, &components)
}

pub fn resolve_object(
    paths: &Paths,
    task: &str,
    arch: &str,
    theorem: &str,
    bindings: &BTreeMap<String, String>,
) -> Result<(PathBuf, String), String> {
    if let Some(rel_path) = bindings.get(task) {
        return Ok((paths.root.join(rel_path), "artifact-bindings".to_string()));
    }
    let parts: Vec<&str> = task.split('.').collect();
    let routine = parts.get(1).copied().unwrap_or("");
    let (pattern, source): (Vec<String>, &str) = if theorem.contains("_UNOPT") {
        (
            vec![
                "**".to_string(),
                "unopt".to_string(),
                format!("{routine}_base.o"),
            ],
            "unopt-base-by-theorem",
        )
    } else {
        (
            vec!["**".to_string(), format!("{routine}.o")],
            "routine-basename",
        )
    };
    let base = paths.pub_dir.join(arch);
    let mut all = Vec::new();
    walk_files(&base, &mut all);
    let mut hits: Vec<PathBuf> = all
        .into_iter()
        .filter(|p| !p.to_string_lossy().replace('\\', "/").contains("/proofs/"))
        .filter(|p| matches_glob_pattern(p, &base, &pattern))
        .collect();
    hits.sort();
    if hits.len() != 1 {
        let rendered = format!(
            "[{}]",
            hits.iter()
                .map(|p| format!("'{}'", rel(&paths.root, p)))
                .collect::<Vec<_>>()
                .join(", ")
        );
        return Err(format!("object resolution for {task} failed: {rendered}"));
    }
    Ok((hits.remove(0), source.to_string()))
}

// ---------------------------------------------------------------------------
// Emitter invocation and parsing
// ---------------------------------------------------------------------------

fn run_emitter(
    paths: &Paths,
    arch: &str,
    task: &str,
    query: &str,
    object_path: &Path,
    spent_allowlist: bool,
    tag: &str,
) -> Result<J, String> {
    fs::create_dir_all(&paths.query_dir)
        .map_err(|e| format!("{}: {e}", paths.query_dir.display()))?;
    fs::create_dir_all(&paths.answer_dir)
        .map_err(|e| format!("{}: {e}", paths.answer_dir.display()))?;
    let safe = task.replace('/', "_");
    let query_path = paths.query_dir.join(format!("{safe}.txt"));
    fs::write(&query_path, query.as_bytes())
        .map_err(|e| format!("{}: {e}", query_path.display()))?;
    let answer_path = paths.answer_dir.join(format!("{tag}__{safe}.ans"));
    if answer_path.exists() {
        let _ = fs::remove_file(&answer_path);
    }
    let emitter = paths
        .emitters
        .get(arch)
        .ok_or_else(|| format!("unknown arch {arch}"))?
        .clone();
    let mut cmd: Vec<String> = vec![
        emitter.to_string_lossy().into_owned(),
        "--task".to_string(),
        task.to_string(),
        "--query".to_string(),
        rel(&paths.root, &query_path),
        "--object".to_string(),
        rel(&paths.root, object_path),
        "--mode".to_string(),
        "answer".to_string(),
        "--out".to_string(),
        rel(&paths.root, &answer_path),
    ];
    if spent_allowlist {
        cmd.push("--spent".to_string());
        cmd.push("--spent-manifest".to_string());
        cmd.push("research/axis-a/disclosed-development-allowlist.json".to_string());
    }
    let mut child = Command::new(&cmd[0])
        .args(&cmd[1..])
        .current_dir(&paths.root)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("{e}"))?;
    let started = Instant::now();
    let mut status = None;
    loop {
        match child.try_wait() {
            Ok(Some(s)) => {
                status = Some(s);
                break;
            }
            Ok(None) => {
                if started.elapsed() > Duration::from_secs(180) {
                    let _ = child.kill();
                    let _ = child.wait();
                    return Err("Command timed out after 180 seconds".to_string());
                }
                thread::sleep(Duration::from_millis(10));
            }
            Err(e) => return Err(format!("{e}")),
        }
    }
    let output = child.wait_with_output().map_err(|e| format!("{e}"))?;
    let _ = status;
    let exit_code = output.status.code().unwrap_or(-1) as i64;
    let stdout = String::from_utf8_lossy(&output.stdout).into_owned();
    let stderr = String::from_utf8_lossy(&output.stderr).into_owned();
    let combined = if stderr.is_empty() {
        stdout.clone()
    } else {
        format!("{stdout}\n{stderr}")
    };
    let root_text = paths.root.to_string_lossy().into_owned();
    let mut lines: Vec<String> = combined
        .lines()
        .map(|line| line.trim())
        .filter(|line| !line.is_empty())
        .map(|line| {
            line.replace(&format!("{root_text}/"), "")
                .replace(&root_text, ".")
        })
        .collect();
    let last_line = lines.pop().unwrap_or_default();
    let route_reasons: Vec<J> = lines
        .iter()
        .filter(|line| line.starts_with("ROUTE_REASON"))
        .map(|line| J::str(line.clone()))
        .collect();
    let emitted = exit_code == 0
        && answer_path.is_file()
        && fs::metadata(&answer_path)
            .map(|m| m.len() > 0)
            .unwrap_or(false);
    let mut all_lines = lines;
    if !last_line.is_empty() {
        all_lines.push(last_line.clone());
    }
    let command = format!("{}", {
        let mut parts = vec![rel(&paths.root, Path::new(&cmd[0]))];
        parts.extend(cmd[1..].iter().cloned());
        parts.join(" ")
    });
    let (answer_bytes, answer_sha) = if emitted {
        (
            fs::metadata(&answer_path)
                .map(|m| m.len() as i64)
                .unwrap_or(0),
            sha256_file(&answer_path)?,
        )
    } else {
        (0, String::new())
    };
    Ok(J::obj(vec![
        ("command", J::str(command)),
        ("exit_code", J::int(exit_code)),
        ("emitted", J::bool(emitted)),
        ("answer_bytes", J::int(answer_bytes)),
        ("answer_sha256", J::str(answer_sha)),
        ("lines", J::Arr(all_lines.into_iter().map(J::str).collect())),
        ("route_reasons", J::Arr(route_reasons)),
        ("last_line", J::str(last_line)),
    ]))
}

fn route_lines(result: &J) -> Vec<String> {
    result
        .get("route_reasons")
        .and_then(J::as_arr)
        .map(|items| {
            items
                .iter()
                .filter_map(|v| v.as_str().map(|s| s.to_string()))
                .collect()
        })
        .unwrap_or_default()
}

pub fn parse_decoded_plan(
    result: &J,
    query_form: &J,
) -> Result<(Option<J>, Option<String>), String> {
    let arm_re = compile(
        r"^ROUTE_REASON reason=montgomery idiom=(\S+) op=(\S+) almost=(true|false) product=(\d+)\.\.(\d+) reduction=(\d+)\.\.(\d+) correction=(\d+)\.\.(\d+) rotation=(\S+)\.\.(\S+) selects=(\d+)",
    )?;
    let x86_re = compile(
        r"^ROUTE_REASON reason=montgomery-x86 idiom=(\S+) op=(\S+) product=(\d+)\.\.(\d+) reduction=(\d+)\.\.(\d+) correction=(\d+)\.\.(\d+) rotation=(\S+)\.\.(\S+) selects=(\d+)",
    )?;
    let detail_re = compile(r"reason=(montgomery-[a-z0-9-]+) op=(\S+) limbs=(\d+)")?;
    let x86_structure_re = compile(r"reason=montgomery-x86-structure detail=([a-z0-9-]+)")?;
    let mut plan = None;
    let mut detail: Option<String> = None;
    let limbs = query_form.get("limbs").cloned().unwrap_or(J::Null);
    let almost_q = get_bool(query_form, "almost").unwrap_or(false);
    for line in route_lines(result) {
        if let Some(m) = arm_re.match_anchored(&line) {
            let g = |i| m.group(&line, i).unwrap_or("").to_string();
            plan = Some(J::obj(vec![
                ("idiom", J::str(g(1))),
                ("op", J::str(g(2))),
                ("almost", J::bool(g(3) == "true")),
                ("limbs", limbs.clone()),
                ("product", J::str(format!("{}..{}", g(4), g(5)))),
                ("reduction", J::str(format!("{}..{}", g(6), g(7)))),
                ("correction", J::str(format!("{}..{}", g(8), g(9)))),
                ("rotation", J::str(format!("{}..{}", g(10), g(11)))),
                ("selects", J::int(g(12).parse::<i64>().unwrap_or(0))),
                ("route_line", J::str(line.clone())),
            ]));
            continue;
        }
        if let Some(m) = x86_re.match_anchored(&line) {
            let g = |i| m.group(&line, i).unwrap_or("").to_string();
            plan = Some(J::obj(vec![
                ("idiom", J::str(g(1))),
                ("op", J::str(g(2))),
                ("almost", J::bool(almost_q)),
                ("limbs", limbs.clone()),
                ("product", J::str(format!("{}..{}", g(3), g(4)))),
                ("reduction", J::str(format!("{}..{}", g(5), g(6)))),
                ("correction", J::str(format!("{}..{}", g(7), g(8)))),
                ("rotation", J::str(format!("{}..{}", g(9), g(10)))),
                ("selects", J::int(g(11).parse::<i64>().unwrap_or(0))),
                ("route_line", J::str(line.clone())),
            ]));
            continue;
        }
        if let Some(m) = detail_re.find(&line) {
            let idiom = m.group(&line, 1).unwrap_or("");
            if idiom != "montgomery" && idiom != "montgomery-x86" {
                detail = Some(idiom.to_string());
                continue;
            }
        }
        if let Some(m) = x86_structure_re.find(&line) {
            detail = m.group(&line, 1).map(|s| s.to_string());
        }
    }
    Ok((plan, detail))
}

pub fn classify_refusal(result: &J) -> Result<(String, String, String), String> {
    let last = get_str(result, "last_line").unwrap_or("").to_string();
    if get_bool(result, "emitted") == Some(true) {
        return Ok(("emitted".to_string(), "emitted".to_string(), last));
    }
    let held_re = compile(r#"refused: held-out marker "([^"]+)""#)?;
    if let Some(m) = held_re.find(&last) {
        let marker = m.group(&last, 1).unwrap_or("");
        return Ok((
            "policy_guard_held_out".to_string(),
            format!("guard-held-out:{marker}"),
            last,
        ));
    }
    if last.contains("not a bignum add/sub") {
        return Ok((
            "op_registry_refusal".to_string(),
            "op-token-not-registered".to_string(),
            last,
        ));
    }
    if last == "unrecognised postcondition equality shape" {
        return Ok((
            "statement_parse_refusal".to_string(),
            "unrecognised-postcondition-equality-shape".to_string(),
            last,
        ));
    }
    if last.contains("cannot find nonoverlapping shape in query") {
        return Ok((
            "statement_parse_refusal".to_string(),
            "no-nonoverlapping-shape".to_string(),
            last,
        ));
    }
    if last.starts_with("REFUSED at close:") {
        if last.contains("almost_montgomery_square") {
            return Ok((
                "close_refusal".to_string(),
                "almost-montgomery-square-no-constructor".to_string(),
                last,
            ));
        }
        if last.contains("parses as variable-length modifier") {
            return Ok((
                "close_refusal".to_string(),
                "variable-length-modifier-no-close".to_string(),
                last,
            ));
        }
        if last.contains("no constructor is registered") {
            return Ok((
                "close_refusal".to_string(),
                "no-registered-constructor".to_string(),
                last,
            ));
        }
        return Ok((
            "close_refusal".to_string(),
            "close-refusal-other".to_string(),
            last,
        ));
    }
    if last.starts_with("REFUSED by structure:") {
        let reason_re = compile(r"\(reason=([a-z0-9-]+)\)")?;
        if let Some(m) = reason_re.find(&last) {
            return Ok((
                "structure_refusal".to_string(),
                m.group(&last, 1).unwrap_or("").to_string(),
                last,
            ));
        }
        let x86_re = compile(r"is not a recognised x86 Montgomery shape \(([a-z0-9-]+)\)")?;
        if let Some(m) = x86_re.find(&last) {
            return Ok((
                "structure_refusal".to_string(),
                m.group(&last, 1).unwrap_or("").to_string(),
                last,
            ));
        }
        if last.contains("returns at offset") && last.contains("postcondition names pc") {
            return Ok((
                "structure_refusal".to_string(),
                "x86-return-offset-mismatch".to_string(),
                last,
            ));
        }
        return Ok((
            "structure_refusal".to_string(),
            "structure-refusal-other".to_string(),
            last,
        ));
    }
    Ok(("unclassified".to_string(), "unclassified".to_string(), last))
}

fn missing_relations() -> BTreeMap<&'static str, (&'static str, &'static str)> {
    let mut m = BTreeMap::new();
    m.insert(
        "montgomery-core-theorem-cheated",
        (
            "decoded KaratsubaProduct plan (`montgomery-karatsuba`); its only close cites an `<OP>_CORE_CORRECT` theorem proved by CHEAT_TAC in the benchmark setup",
            "an independent Karatsuba product split (sign-magnitude/vector partial products) composed with the Montgomery reduction; the dev-corpus constructor proves a schoolbook product + unrolled word-carry rounds with its own constant modulus, not a Karatsuba product",
        ),
    );
    m.insert(
        "montgomery-karatsuba-no-vector-product",
        (
            "Karatsuba-product candidate selected by the sign-magnitude cross (`cneg`/`csetm`/`cinv`/`eor`) but missing the vectorised partial-product relation (scalar unopt/base product)",
            "a scalar Karatsuba product split and sign-magnitude lift; the dev constructor's schoolbook product decomposition and step-indexed layout do not match this scalar Karatsuba slice",
        ),
    );
    m.insert(
        "montgomery-karatsuba-almost-unregistered",
        (
            "almost-Montgomery Karatsuba variant: `classify_mont_karatsuba` refuses `almost` before product splitting",
            "Karatsuba product split plus an almost-Montgomery congruence correction tail (the registered almost closes are word-carry p256/p384 only)",
        ),
    );
    m.insert(
        "montgomery-word-no-nprime-multiply",
        (
            "per-word `n'` constant multiply not recognised: the recogniser admits only the fixed p256/p384 `MONT_CONSTANTS` value set",
            "modulus-constant propagation from the decoded object (`C` and `n' = C^-1 mod 2^64`) and a general word-rotation recogniser; the dev constructor hard-codes its synthetic `p_dev_n` constants and layout",
        ),
    );
    m.insert(
        "montgomery-x86-almost-unregistered",
        (
            "x86 `mulx` dual-carry almost-Montgomery shape has no ported close (`classify_mont_x86` refuses almost when `mulx` is present)",
            "almost-Montgomery congruence tail for the x86 `MulxDualCarry` product engine (both halves reach `adcx`/`adox`)",
        ),
    );
    m.insert(
        "montgomery-x86-select-count",
        (
            "x86 correction region select count differs from the required `limbs` `cmov` selects",
            "general decoded correction-select recogniser for this field modulus form; the p256/p384 word-carry closers assume their own select count",
        ),
    );
    m.insert(
        "montgomery-x86-no-nprime-multiply",
        (
            "x86 constant-factor `n'` multiply not recognised for this field modulus",
            "modulus-constant propagation for the x86 `mul`/`mulx` n'-multiply",
        ),
    );
    m.insert(
        "unrecognised-postcondition-equality-shape",
        (
            "congruence square `(z == inverse_mod p R * a EXP 2) (mod p)` is not typed: `parse_nat_at` maps the `==` branch only to `NatAMontMul`",
            "a typed almost-Montgomery square conclusion plus an almost-Montgomery square congruence close (none registered for word-carry/fold-rotate)",
        ),
    );
    m.insert(
        "almost-montgomery-square-no-constructor",
        (
            "variable-length almost-Montgomery square parsed as a constructive gap (no constructor registered)",
            "almost-Montgomery square congruence constructor and close",
        ),
    );
    m.insert(
        "no-nonoverlapping-shape",
        (
            "x86 `ALLPAIRS nonoverlapping` variable-length query form is not parsed (underlying routine also loops over `val k` with modulus in memory)",
            "x86 variable-length statement parser plus dynamic-modulus loop constructor",
        ),
    );
    m.insert(
        "variable-length-modifier-no-close",
        (
            "variable-length loop over `val k` with modulus read from memory `(m,val k)`; no structural close (reported gap: full long division of a k-limb value mod an odd n)",
            "loop-inductive-step constructor over k limbs with modulus propagation from memory; the dev constructor is fixed-width unrolled with embedded modulus constants and exact step indices",
        ),
    );
    m.insert(
        "x86-return-offset-mismatch",
        (
            "x86 generic variable-length object returns at offset 0x177 while the statement names pc + 0x169 (0x169 is not the epilogue pop entry)",
            "variable-length loop span/exit resolution plus a dynamic-modulus Montgomery constructor",
        ),
    );
    m.insert(
        "op-token-not-registered",
        (
            "emitter task registry has no `amontmul` token; the public query is a variable-length almost-Montgomery multiply with modulus in memory",
            "register the `amontmul` op token and implement the variable-length almost-Montgomery loop constructor",
        ),
    );
    m
}

pub fn missing_relation_for(token: &str, query_shape: &str) -> (String, String) {
    if token.starts_with("guard-held-out") {
        return (
            "held-out policy refusal before shape decoding; task/object carry a held-out marker and are not in the disclosed development allow-list".to_string(),
            "none for this constructor step: resolve the disclosure/held-out policy separately; no constructor was decoded".to_string(),
        );
    }
    let map = missing_relations();
    let mut base = token;
    if !map.contains_key(base) {
        if query_shape.ends_with("mont_sqr_almost") || query_shape.ends_with("mont_unknown_almost")
        {
            base = "unrecognised-postcondition-equality-shape";
        } else {
            base = "variable-length-modifier-no-close";
        }
    }
    let (relation, requirement) = map.get(base).copied().unwrap_or(("", ""));
    (relation.to_string(), requirement.to_string())
}

pub fn validate_checked_verdict(line: &str, theorem: &str, object_sha: &str) -> (bool, String) {
    if line.trim().is_empty() {
        return (false, "checked_verdict is empty".to_string());
    }
    let line = line.trim();
    if !line.contains(&format!("theorem={theorem}")) {
        return (false, "checked_verdict theorem does not match".to_string());
    }
    if !line.contains(&format!("object_sha256={object_sha}")) {
        return (
            false,
            "checked_verdict object_sha256 does not match object".to_string(),
        );
    }
    if !line.contains("hyp=0") {
        return (false, "checked_verdict lacks hyp=0".to_string());
    }
    if !line.contains("frees=0") {
        return (false, "checked_verdict lacks frees=0".to_string());
    }
    if !(line.contains("mask=[1, 2, 3]")
        || line.contains("mask=1,2,3")
        || line.contains("axiom_mask=1,2,3")
        || line.contains("axiom_mask=[1, 2, 3]"))
    {
        return (false, "checked_verdict lacks mask 1,2,3".to_string());
    }
    (true, "valid checked verdict".to_string())
}

pub fn validate_dev_verdict(line: &str, theorem: &str, object_sha: &str) -> (bool, String) {
    if !line.starts_with(&format!("===VERDICT=== status=checked theorem={theorem} ")) {
        return (
            false,
            "not a checked verdict line for the theorem".to_string(),
        );
    }
    if !line.contains(&format!("object_sha256={object_sha}")) {
        return (false, "object_sha256 does not match dev object".to_string());
    }
    if !line.contains("hyp=0") {
        return (false, "lacks hyp=0".to_string());
    }
    if !line.contains("frees=0") {
        return (false, "lacks frees=0".to_string());
    }
    if !line.contains("axiom_mask=1,2,3") {
        return (false, "lacks axiom_mask=1,2,3".to_string());
    }
    (true, "valid dev verdict line".to_string())
}

fn validate_dev_line_unused() {}

fn build_dev_witnesses(paths: &Paths) -> Result<Vec<J>, String> {
    let manifest = read_json(&paths.dev_manifest)?;
    let widths = manifest
        .get("montmul")
        .and_then(|m| m.get("widths"))
        .and_then(J::as_arr)
        .ok_or_else(|| "dev manifest missing montmul.widths".to_string())?;
    let mut width_map: BTreeMap<i64, J> = BTreeMap::new();
    for entry in widths {
        if let Some(n) = get_i64(entry, "n") {
            width_map.insert(n, entry.clone());
        }
    }
    let mut witnesses = Vec::new();
    for n in DEV_WIDTHS {
        let theorem = format!("BIGNUM_MONTMUL_DEV_N{n}_CORRECT");
        let object_rel = format!("research/dev-corpus/mont/bignum_montmul_dev_n{n}.o");
        let object_path = paths.root.join(&object_rel);
        let object_sha = sha256_file(&object_path)?;
        let entry = width_map
            .get(&n)
            .ok_or_else(|| format!("dev manifest missing width {n}"))?;
        if get_str(entry, "object_sha256") != Some(object_sha.as_str()) {
            return Err(format!("dev manifest digest mismatch for width {n}"));
        }
        let receipt = paths
            .dev_receipts
            .get(&n)
            .ok_or_else(|| format!("missing dev receipt for width {n}"))?
            .clone();
        let receipt_text = read_text(&receipt)?;
        let prefix = format!("===VERDICT=== status=checked theorem={theorem} ");
        let line = receipt_text
            .lines()
            .find(|line| line.starts_with(&prefix))
            .map(|line| line.trim().to_string())
            .ok_or_else(|| {
                format!(
                    "missing dev verdict line n={n} in {}",
                    rel(&paths.root, &receipt)
                )
            })?;
        let (ok, reason) = validate_dev_verdict(&line, &theorem, &object_sha);
        if !ok {
            return Err(format!("invalid dev witness n={n}: {reason}"));
        }
        witnesses.push(J::obj(vec![
            ("n", J::int(n)),
            ("theorem", J::str(theorem)),
            ("source_class", J::str("private_dev_corpus")),
            ("arch", J::str("arm")),
            (
                "shape_key",
                J::str(format!(
                    "arm:dev-corpus-unrolled-schoolbook-wordcarry:montmul:{n}:almost=false"
                )),
            ),
            ("verdict", J::str("checked")),
            ("verdict_line", J::str(line)),
            ("verdict_receipt", J::str(rel(&paths.root, &receipt))),
            ("verdict_receipt_sha256", J::str(sha256_file(&receipt)?)),
            ("object", J::str(object_rel)),
            ("object_sha256", J::str(object_sha)),
        ]));
    }
    Ok(witnesses)
}

fn load_observations(
    paths: &Paths,
    accepted_tasks: &BTreeSet<String>,
) -> Result<BTreeMap<String, (PathBuf, J)>, String> {
    let mut found = BTreeMap::new();
    if !paths.observations.is_dir() {
        return Ok(found);
    }
    let Ok(entries) = fs::read_dir(&paths.observations) else {
        return Ok(found);
    };
    let mut dirs: Vec<PathBuf> = entries.flatten().map(|e| e.path()).collect();
    dirs.sort();
    for dir in dirs {
        if !dir.is_dir() {
            continue;
        }
        let path = dir.join("observation.json");
        if !path.is_file() {
            continue;
        }
        let doc = read_json(&path)?;
        let task = doc.get("task").map(|v| v.py_str()).unwrap_or_default();
        if accepted_tasks.contains(&task) {
            found.insert(task, (path, doc));
        }
    }
    Ok(found)
}

fn build_production_witnesses(
    paths: &Paths,
    coverage_rows: &[BTreeMap<String, String>],
    observations: &BTreeMap<String, (PathBuf, J)>,
    emitted_witness_rows: &[J],
) -> Result<(Vec<J>, Vec<J>), String> {
    let mut by_task: BTreeMap<String, J> = BTreeMap::new();
    for row in emitted_witness_rows {
        if let Some(task) = get_str(row, "task") {
            by_task.insert(task.to_string(), row.clone());
        }
    }
    let mut witnesses = Vec::new();
    let mut missing = Vec::new();
    for cov in coverage_rows {
        let task = cov.get("task").cloned().unwrap_or_default();
        let Some(emitted) = by_task.get(&task) else {
            continue;
        };
        if get_bool(emitted, "emitted") != Some(true) {
            missing.push(J::obj(vec![
                ("task", J::str(task)),
                (
                    "reason",
                    J::str("accepted row did not emit in the current classifier run"),
                ),
            ]));
            continue;
        }
        let theorem = task.split('.').nth(2).unwrap_or("").to_string();
        let object_rel = get_str(emitted, "object").unwrap_or("").to_string();
        let object_sha = get_str(emitted, "object_sha256").unwrap_or("").to_string();
        let Some((obs_path, doc)) = observations.get(&task) else {
            missing.push(J::obj(vec![
                ("task", J::str(task)),
                (
                    "reason",
                    J::str("no observation.json checked verdict record"),
                ),
            ]));
            continue;
        };
        let adjudication = doc.get("adjudication").cloned().unwrap_or(J::Null);
        let verdict = adjudication
            .get("checked_verdict")
            .and_then(J::as_str)
            .unwrap_or("")
            .to_string();
        let (ok, reason) = validate_checked_verdict(&verdict, &theorem, &object_sha);
        if !ok {
            missing.push(J::obj(vec![
                ("task", J::str(task)),
                ("reason", J::str(reason)),
            ]));
            continue;
        }
        witnesses.push(J::obj(vec![
            ("task", J::str(task)),
            ("arch", J::str(cov.get("arch").cloned().unwrap_or_default())),
            ("theorem", J::str(theorem)),
            (
                "shape_key",
                J::str(get_str(emitted, "shape_key").unwrap_or("")),
            ),
            ("source_class", J::str("exposed")),
            ("verdict", J::str("checked")),
            ("checked_verdict", J::str(verdict.trim())),
            ("observation", J::str(rel(&paths.root, obs_path))),
            ("observation_sha256", J::str(sha256_file(obs_path)?)),
            ("object", J::str(object_rel)),
            ("object_sha256", J::str(object_sha)),
        ]));
    }
    witnesses.sort_by(|a, b| {
        get_str(a, "task")
            .unwrap_or("")
            .cmp(get_str(b, "task").unwrap_or(""))
    });
    missing.sort_by(|a, b| {
        get_str(a, "task")
            .unwrap_or("")
            .cmp(get_str(b, "task").unwrap_or(""))
    });
    Ok((witnesses, missing))
}

pub fn shape_key_for_plan(arch: &str, plan: Option<&J>, query_form: &J) -> Option<String> {
    let plan = plan?;
    let limbs = match plan.get("limbs") {
        Some(J::Null) | None => query_form
            .get("limbs_expr")
            .map(|v| v.py_str())
            .unwrap_or_default(),
        Some(other) => other.py_str(),
    };
    let almost = if get_bool(plan, "almost").unwrap_or(false) {
        "true"
    } else {
        "false"
    };
    Some(format!(
        "{arch}:{}:{}:{limbs}:almost={almost}",
        get_str(plan, "idiom").unwrap_or(""),
        get_str(plan, "op").unwrap_or("")
    ))
}

pub fn dev_shape_match_reason(plan: Option<&J>, refusal_token: &str) -> String {
    if let Some(plan) = plan {
        if get_str(plan, "idiom") == Some("montgomery-karatsuba") {
            return "decoded plan is KaratsubaProduct (sign-magnitude/vector product); dev constructor's schoolbook product + unrolled word-carry layout/constants do not match".to_string();
        }
        return format!(
            "decoded plan idiom {} is not the dev synthetic unrolled schoolbook word-carry constant-modulus layout",
            get_str(plan, "idiom").unwrap_or("")
        );
    }
    if refusal_token.starts_with("guard-held-out") {
        return "not decoded: held-out guard refused before shape decoding".to_string();
    }
    if matches!(
        refusal_token,
        "unrecognised-postcondition-equality-shape"
            | "no-nonoverlapping-shape"
            | "op-token-not-registered"
    ) {
        return format!("not decoded: {refusal_token}");
    }
    if matches!(
        refusal_token,
        "variable-length-modifier-no-close" | "x86-return-offset-mismatch"
    ) {
        return "variable-length loop with modulus in memory, not the dev fixed-width unrolled constant-modulus layout".to_string();
    }
    if refusal_token.starts_with("montgomery-x86-") {
        return format!(
            "x86 decoder refused ({refusal_token}); dev constructor is ARM fixed-width schoolbook word-carry with embedded modulus constants"
        );
    }
    if refusal_token.starts_with("montgomery-") {
        return format!(
            "ARM decoder refused before plan ({refusal_token}); dev constructor's synthetic layout/constants do not match"
        );
    }
    if refusal_token == "almost-montgomery-square-no-constructor" {
        return "almost-Montgomery square has no parsed/decoded plan; dev constructor is reduced Montgomery multiply".to_string();
    }
    format!("no dev-shape match ({refusal_token})")
}

fn count_by<F: Fn(&J) -> String>(rows: &[J], key: F) -> J {
    let mut counts: BTreeMap<String, i64> = BTreeMap::new();
    for row in rows {
        let value = key(row);
        *counts.entry(value).or_insert(0) += 1;
    }
    J::obj(
        counts
            .into_iter()
            .map(|(k, v)| (k, J::int(v)))
            .collect::<Vec<_>>(),
    )
}

pub fn build_classification(
    root: &Path,
    variant: Variant,
    paths_override: Option<Paths>,
) -> Result<J, String> {
    let paths = paths_override.unwrap_or_else(|| Paths::for_variant(root, variant));
    let problems = read_json(&paths.problems)?;
    let bindings = load_bindings(&paths)?;
    let allow_doc = read_json(&paths.allowlist)?;
    let allow_obj = allow_doc.get("spent").cloned().unwrap_or(J::Null);
    let is_allowed = |task: &str| -> bool {
        allow_obj
            .as_obj()
            .map(|members| members.iter().any(|(k, _)| k == task))
            .unwrap_or(false)
    };
    let coverage_text = read_text(&paths.coverage)?;
    let coverage_rows = parse_csv_dicts(&coverage_text)?;
    let mut unsupported: Vec<BTreeMap<String, String>> = coverage_rows
        .iter()
        .filter(|row| {
            SCOPE_OPS.contains(&row.get("op").map(|s| s.as_str()).unwrap_or(""))
                && row.get("status").map(|s| s.as_str()).unwrap_or("") != "official_accepted"
        })
        .cloned()
        .collect();
    unsupported.sort_by(|a, b| {
        a.get("task")
            .map(|s| s.as_str())
            .unwrap_or("")
            .cmp(b.get("task").map(|s| s.as_str()).unwrap_or(""))
    });
    let mut accepted_mont: Vec<BTreeMap<String, String>> = coverage_rows
        .iter()
        .filter(|row| {
            let op = row.get("op").map(|s| s.as_str()).unwrap_or("");
            (op == "montmul" || op == "montsqr")
                && row.get("status").map(|s| s.as_str()).unwrap_or("") == "official_accepted"
        })
        .cloned()
        .collect();
    accepted_mont.sort_by(|a, b| {
        a.get("task")
            .map(|s| s.as_str())
            .unwrap_or("")
            .cmp(b.get("task").map(|s| s.as_str()).unwrap_or(""))
    });

    let dev_witnesses = build_dev_witnesses(&paths)?;
    let mut dev_by_key: BTreeMap<String, Vec<J>> = BTreeMap::new();
    for witness in &dev_witnesses {
        if let Some(key) = get_str(witness, "shape_key") {
            dev_by_key
                .entry(key.to_string())
                .or_default()
                .push(witness.clone());
        }
    }

    let mut emitted_witness_rows: Vec<J> = Vec::new();
    let mut production_accepted_summary: Vec<J> = Vec::new();
    for cov in &accepted_mont {
        let task = cov.get("task").cloned().unwrap_or_default();
        let entry = problems.get(&task).cloned().unwrap_or(J::Null);
        let query = entry
            .get("query")
            .and_then(J::as_str)
            .ok_or_else(|| format!("public query missing for accepted task {task}"))?
            .to_string();
        let query_form = parse_query_form(&query)?;
        let arch = cov.get("arch").cloned().unwrap_or_default();
        let theorem = task.split('.').nth(2).unwrap_or("").to_string();
        let (object_path, object_source) =
            resolve_object(&paths, &task, &arch, &theorem, &bindings)?;
        let result = run_emitter(
            &paths,
            &arch,
            &task,
            &query,
            &object_path,
            is_allowed(&task),
            "accepted",
        )?;
        let (plan, detail) = parse_decoded_plan(&result, &query_form)?;
        let shape_key = shape_key_for_plan(&arch, plan.as_ref(), &query_form);
        let object_sha = sha256_file(&object_path)?;
        let emitted_witness_row = J::obj(vec![
            ("task", J::str(task.clone())),
            ("arch", J::str(arch.clone())),
            ("op", J::str(cov.get("op").cloned().unwrap_or_default())),
            (
                "family",
                J::str(cov.get("family").cloned().unwrap_or_default()),
            ),
            ("object", J::str(rel(&paths.root, &object_path))),
            ("object_source", J::str(object_source)),
            ("object_sha256", J::str(object_sha)),
            ("query", J::str(query)),
            ("query_form", query_form.clone()),
            ("result", result.clone()),
            ("plan", plan.clone().unwrap_or(J::Null)),
            ("detail", detail.clone().map(J::str).unwrap_or(J::Null)),
            (
                "shape_key",
                shape_key.clone().map(J::str).unwrap_or(J::Null),
            ),
            (
                "emitted",
                J::bool(get_bool(&result, "emitted").unwrap_or(false)),
            ),
        ]);
        emitted_witness_rows.push(emitted_witness_row);
        let mut summary_members: Vec<(String, J)> = vec![
            ("task".to_string(), J::str(task)),
            ("arch".to_string(), J::str(arch)),
            (
                "op".to_string(),
                J::str(cov.get("op").cloned().unwrap_or_default()),
            ),
            (
                "family".to_string(),
                J::str(cov.get("family").cloned().unwrap_or_default()),
            ),
            (
                "query_shape_class".to_string(),
                query_form
                    .get("query_shape_class")
                    .cloned()
                    .unwrap_or(J::Null),
            ),
            (
                "emitted".to_string(),
                J::bool(get_bool(&result, "emitted").unwrap_or(false)),
            ),
        ];
        if variant.v2() {
            summary_members.push((
                "answer_bytes".to_string(),
                result.get("answer_bytes").cloned().unwrap_or(J::Null),
            ));
            summary_members.push((
                "answer_sha256".to_string(),
                result.get("answer_sha256").cloned().unwrap_or(J::Null),
            ));
        }
        summary_members.push((
            "shape_key".to_string(),
            shape_key.map(J::str).unwrap_or(J::Null),
        ));
        summary_members.push(("decoded_plan".to_string(), plan.unwrap_or(J::Null)));
        production_accepted_summary.push(J::obj(summary_members));
    }

    let accepted_tasks: BTreeSet<String> = accepted_mont
        .iter()
        .filter_map(|cov| cov.get("task").cloned())
        .collect();
    let observations = load_observations(&paths, &accepted_tasks)?;
    let (production_witnesses, missing_witnesses) =
        build_production_witnesses(&paths, &accepted_mont, &observations, &emitted_witness_rows)?;
    let mut witness_by_key: BTreeMap<String, Vec<J>> = BTreeMap::new();
    for witness in &production_witnesses {
        if let Some(key) = get_str(witness, "shape_key") {
            witness_by_key
                .entry(key.to_string())
                .or_default()
                .push(witness.clone());
        }
    }

    let mut rows: Vec<J> = Vec::new();
    for cov in &unsupported {
        let task = cov.get("task").cloned().unwrap_or_default();
        let arch = cov.get("arch").cloned().unwrap_or_default();
        let theorem = task.split('.').nth(2).unwrap_or("").to_string();
        let routine = task.split('.').nth(1).unwrap_or("").to_string();
        let entry = problems.get(&task).cloned().unwrap_or(J::Null);
        let query = entry
            .get("query")
            .and_then(J::as_str)
            .ok_or_else(|| format!("public query missing for unsupported task {task}"))?
            .to_string();
        let query_form = parse_query_form(&query)?;
        let (object_path, object_source) =
            resolve_object(&paths, &task, &arch, &theorem, &bindings)?;
        let object_sha = sha256_file(&object_path)?;
        let disclosed = is_allowed(&task);
        let result = run_emitter(
            &paths,
            &arch,
            &task,
            &query,
            &object_path,
            disclosed,
            "unsupported",
        )?;
        let (plan, detail) = parse_decoded_plan(&result, &query_form)?;
        let (refusal_class, refusal_token, refusal_message) = classify_refusal(&result)?;
        let shape_key = shape_key_for_plan(&arch, plan.as_ref(), &query_form);
        let query_shape = get_str(&query_form, "query_shape_class")
            .unwrap_or("")
            .to_string();
        let (relation, requirement) = if get_bool(&result, "emitted") == Some(true) {
            (
                format!(
                    "typed almost-Montgomery square conclusion and close emitted a candidate answer ({} bytes); this is emission, not admission",
                    get_i64(&result, "answer_bytes").unwrap_or(0)
                ),
                "development kernel capture or sanctioned official evaluation/admission; no coverage or ledger cell was changed".to_string(),
            )
        } else {
            missing_relation_for(&refusal_token, &query_shape)
        };
        let same_shape = if let Some(key) = shape_key.as_ref() {
            if let Some(witnesses) = witness_by_key.get(key) {
                let tasks: Vec<J> = witnesses
                    .iter()
                    .map(|w| w.get("task").cloned().unwrap_or(J::str("")))
                    .collect();
                J::obj(vec![
                    ("present", J::bool(true)),
                    ("shape_key", J::str(key.clone())),
                    ("witnesses", J::Arr(tasks)),
                    (
                        "reason",
                        J::str(format!(
                            "{} valid kernel-checked production witness(es) for {key}",
                            witnesses.len()
                        )),
                    ),
                ])
            } else if let Some(witnesses) = dev_by_key.get(key) {
                let theorems: Vec<J> = witnesses
                    .iter()
                    .map(|w| w.get("theorem").cloned().unwrap_or(J::str("")))
                    .collect();
                J::obj(vec![
                    ("present", J::bool(true)),
                    ("shape_key", J::str(key.clone())),
                    ("witnesses", J::Arr(theorems)),
                    (
                        "reason",
                        J::str(format!(
                            "{} valid kernel-checked dev-corpus witness(es) for {key}",
                            witnesses.len()
                        )),
                    ),
                ])
            } else {
                J::obj(vec![
                    ("present", J::bool(false)),
                    ("shape_key", J::str(key.clone())),
                    ("witnesses", J::Arr(Vec::new())),
                    (
                        "reason",
                        J::str(format!("no valid kernel-checked constructor witness for decoded shape {key}; dev-corpus witnesses cover only the synthetic fixed-width constant-modulus layout")),
                    ),
                ])
            }
        } else {
            J::obj(vec![
                ("present", J::bool(false)),
                ("shape_key", J::Null),
                ("witnesses", J::Arr(Vec::new())),
                (
                    "reason",
                    J::str(format!(
                        "no decoded plan (refusal={refusal_token}); conservative false"
                    )),
                ),
            ])
        };
        let emitter_path = paths
            .emitters
            .get(&arch)
            .cloned()
            .ok_or_else(|| format!("unknown arch {arch}"))?;
        let result_command = get_str(&result, "command").unwrap_or("").to_string();
        let result_route_reasons = result
            .get("route_reasons")
            .cloned()
            .unwrap_or(J::Arr(Vec::new()));
        rows.push(J::obj(vec![
            ("task", J::str(task)),
            ("arch", J::str(arch)),
            ("routine", J::str(routine)),
            ("theorem", J::str(theorem)),
            ("op", J::str(cov.get("op").cloned().unwrap_or_default())),
            (
                "family",
                J::str(cov.get("family").cloned().unwrap_or_default()),
            ),
            ("query_sha256", J::str(sha256_bytes(query.as_bytes()))),
            ("object", J::str(rel(&paths.root, &object_path))),
            ("object_source", J::str(object_source)),
            ("object_sha256", J::str(object_sha)),
            ("query_shape_class", J::str(query_shape)),
            ("query_form", query_form),
            ("disclosed_development", J::bool(disclosed)),
            ("emitter", J::str(rel(&paths.root, &emitter_path))),
            ("emitter_sha256", J::str(sha256_file(&emitter_path)?)),
            ("command", J::str(result_command)),
            (
                "exit_code",
                J::int(get_i64(&result, "exit_code").unwrap_or(0)),
            ),
            (
                "emitted",
                J::bool(get_bool(&result, "emitted").unwrap_or(false)),
            ),
            (
                "answer_bytes",
                J::int(get_i64(&result, "answer_bytes").unwrap_or(0)),
            ),
            (
                "answer_sha256",
                J::str(get_str(&result, "answer_sha256").unwrap_or("")),
            ),
            ("decoded_plan", plan.clone().unwrap_or(J::Null)),
            ("decoder_candidate", j_opt_str(detail.clone())),
            ("route_reasons", result_route_reasons),
            ("refusal_class", J::str(refusal_class)),
            ("refusal_token", J::str(refusal_token.clone())),
            ("refusal_message", J::str(refusal_message)),
            ("missing_relation", J::str(relation)),
            ("next_constructor_requirement", J::str(requirement)),
            ("dev_shape_match", J::bool(false)),
            (
                "dev_shape_match_reason",
                J::str(dev_shape_match_reason(plan.as_ref(), &refusal_token)),
            ),
            ("same_shape_kernel_constructor", same_shape),
        ]));
    }

    let counts_by_class = count_by(&rows, |r| {
        get_str(r, "refusal_class").unwrap_or("").to_string()
    });
    let counts_by_token = count_by(&rows, |r| {
        get_str(r, "refusal_token").unwrap_or("").to_string()
    });
    let counts_by_query = count_by(&rows, |r| {
        get_str(r, "query_shape_class").unwrap_or("").to_string()
    });
    let mut by_arch_op: BTreeMap<String, i64> = BTreeMap::new();
    let mut plan_idioms: BTreeMap<String, i64> = BTreeMap::new();
    for row in &rows {
        let key = format!(
            "{}.{}",
            get_str(row, "arch").unwrap_or(""),
            get_str(row, "op").unwrap_or("")
        );
        *by_arch_op.entry(key).or_insert(0) += 1;
        let idiom = row
            .get("decoded_plan")
            .and_then(|p| get_str(p, "idiom"))
            .unwrap_or("none")
            .to_string();
        *plan_idioms.entry(idiom).or_insert(0) += 1;
    }
    let emitted_count = rows
        .iter()
        .filter(|r| get_bool(r, "emitted") == Some(true))
        .count() as i64;
    let guard_refused = rows
        .iter()
        .filter(|r| get_str(r, "refusal_class") == Some("policy_guard_held_out"))
        .count() as i64;
    let disclosed_rows = rows
        .iter()
        .filter(|r| get_bool(r, "disclosed_development") == Some(true))
        .count() as i64;
    let dev_shape_matches = rows
        .iter()
        .filter(|r| get_bool(r, "dev_shape_match") == Some(true))
        .count() as i64;
    let same_shape_true = rows
        .iter()
        .filter(|r| {
            r.get("same_shape_kernel_constructor")
                .and_then(|s| get_bool(s, "present"))
                == Some(true)
        })
        .count() as i64;

    let mut accepted_shape_keys: BTreeSet<String> = BTreeSet::new();
    for entry in &production_accepted_summary {
        if let Some(key) = get_str(entry, "shape_key") {
            if !key.is_empty() {
                accepted_shape_keys.insert(key.to_string());
            }
        }
    }
    let mut accepted_production_rows = production_accepted_summary;
    accepted_production_rows.sort_by(|a, b| {
        get_str(a, "task")
            .unwrap_or("")
            .cmp(get_str(b, "task").unwrap_or(""))
    });

    let emit_path = paths.emitters.get("arm").cloned().unwrap_or_default();
    let emit_x86_path = paths.emitters.get("x86").cloned().unwrap_or_default();
    let emitter_entry = |path: &Path| -> Result<J, String> {
        Ok(J::obj(vec![
            ("path", J::str(rel(&paths.root, path))),
            ("sha256", J::str(sha256_file(path)?)),
            (
                "bytes",
                J::int(fs::metadata(path).map(|m| m.len() as i64).unwrap_or(0)),
            ),
        ]))
    };
    let document = J::obj(vec![
        ("schema", J::str(variant.schema())),
        ("base_commit", J::str(variant.base_commit())),
        ("branch", J::str("staging")),
        (
            "scope",
            J::obj(vec![
                (
                    "ops",
                    J::Arr(SCOPE_OPS.iter().map(|s| J::str(*s)).collect()),
                ),
                (
                    "coverage_rows_total",
                    J::int(coverage_rows.len() as i64),
                ),
                ("unsupported_mont_rows", J::int(rows.len() as i64)),
                ("emitted", J::int(emitted_count)),
                ("guard_refused", J::int(guard_refused)),
                (
                    "disclosed_development_rows",
                    J::int(disclosed_rows),
                ),
            ]),
        ),
        ("outcome", J::str(variant.outcome())),
        ("outcome_summary", J::str(variant.outcome_summary())),
        (
            "dev_constructor",
            J::obj(vec![
                (
                    "description",
                    J::str("Committed width-general dev-corpus montmul helper/generator: fixed-width unrolled schoolbook full 2n-limb product followed by n in-place short Montgomery rounds and a mask/select correction, with embedded modulus C = 2^(64n) - p_dev_n and n' = C^-1 mod 2^64."),
                ),
                (
                    "supported_widths",
                    J::Arr(DEV_WIDTHS.iter().map(|v| J::int(*v)).collect()),
                ),
                (
                    "scheme",
                    J::str("full 2n-limb schoolbook product, then n in-place Montgomery rounds (subtract q_i*C at word i, add q_i at word n+i), then one correction"),
                ),
                (
                    "modulus_family",
                    J::str("p_dev_n = 2^(64n) - C_n, C_n = 2^32 + 2n + 1"),
                ),
                (
                    "generator_scratch_reference",
                    J::Arr(vec![
                        J::str(".bench/xcii637/gen_tactics.py"),
                        J::str(".bench/xcii637/gen_helpers.py"),
                        J::str(".bench/xcii637/recur_n4_full.tactic"),
                    ]),
                ),
                ("tracked_inputs_only", J::bool(true)),
                ("manifest", J::str(rel(&paths.root, &paths.dev_manifest))),
                (
                    "manifest_sha256",
                    J::str(sha256_file(&paths.dev_manifest)?),
                ),
                (
                    "kernel_witness_count",
                    J::int(dev_witnesses.len() as i64),
                ),
                (
                    "all_widths_kernel_checked",
                    J::bool(dev_witnesses.len() == DEV_WIDTHS.len()),
                ),
                (
                    "production_rows_matching",
                    J::Arr(
                        rows.iter()
                            .filter(|r| get_bool(r, "dev_shape_match") == Some(true))
                            .filter_map(|r| get_str(r, "task").map(J::str))
                            .collect(),
                    ),
                ),
                ("search_note", J::str(variant.search_note())),
                ("witnesses", J::Arr(dev_witnesses.clone())),
            ]),
        ),
        (
            "witnesses",
            J::obj(vec![
                (
                    "rule",
                    J::str("A same-shape constructor witness is a kernel checked_verdict or ===VERDICT=== status=checked line with hyp=0, frees=0, mask 1,2,3 and object_sha256 bound to the row object; validated fail-closed."),
                ),
                (
                    "dev_corpus_montmul",
                    J::Arr(dev_witnesses),
                ),
                (
                    "production_mont_constructors",
                    J::Arr(production_witnesses),
                ),
                (
                    "production_accepted_without_checked_verdict",
                    J::Arr(missing_witnesses),
                ),
                (
                    "accepted_production_shape_keys",
                    J::Arr(
                        accepted_shape_keys
                            .into_iter()
                            .map(J::str)
                            .collect(),
                    ),
                ),
            ]),
        ),
        (
            "emitter_identity",
            J::obj(vec![
                ("emit", emitter_entry(&emit_path)?),
                ("emit_x86", emitter_entry(&emit_x86_path)?),
            ]),
        ),
        (
            "counts",
            J::obj(vec![
                ("by_refusal_class", counts_by_class),
                ("by_refusal_token", counts_by_token),
                ("by_query_shape_class", counts_by_query),
                (
                    "by_arch_op",
                    J::obj(
                        by_arch_op
                            .into_iter()
                            .map(|(k, v)| (k, J::int(v)))
                            .collect::<Vec<_>>(),
                    ),
                ),
                (
                    "by_decoded_idiom",
                    J::obj(
                        plan_idioms
                            .into_iter()
                            .map(|(k, v)| (k, J::int(v)))
                            .collect::<Vec<_>>(),
                    ),
                ),
                ("dev_shape_matches", J::int(dev_shape_matches)),
                (
                    "same_shape_kernel_constructor_true",
                    J::int(same_shape_true),
                ),
            ]),
        ),
        (
            "accepted_production_rows",
            J::Arr(accepted_production_rows),
        ),
        ("rows", J::Arr(rows)),
    ]);
    Ok(document)
}

fn csv_value(row: &J, plan: &J, key: &str) -> String {
    match key {
        "task" | "arch" | "routine" | "op" | "family" | "object" | "query_shape_class"
        | "refusal_class" | "refusal_token" | "refusal_message" => {
            get_str(row, key).unwrap_or("").to_string()
        }
        "decoded_plan_present" => {
            if matches!(plan, J::Obj(_)) {
                "yes".to_string()
            } else {
                "no".to_string()
            }
        }
        "decoded_idiom" => get_str(plan, "idiom").unwrap_or("").to_string(),
        "decoded_op" => get_str(plan, "op").unwrap_or("").to_string(),
        "decoded_almost" => {
            if matches!(plan, J::Obj(_)) {
                if get_bool(plan, "almost") == Some(true) {
                    "true".to_string()
                } else {
                    "false".to_string()
                }
            } else {
                String::new()
            }
        }
        "decoded_limbs" => match plan.get("limbs") {
            Some(J::Null) | None => String::new(),
            Some(v) => v.py_str(),
        },
        "decoder_candidate" => get_str(row, "decoder_candidate").unwrap_or("").to_string(),
        "dev_shape_match" => {
            if get_bool(row, "dev_shape_match") == Some(true) {
                "yes".to_string()
            } else {
                "no".to_string()
            }
        }
        "same_shape_kernel_constructor" => {
            let present = row
                .get("same_shape_kernel_constructor")
                .and_then(|s| get_bool(s, "present"))
                == Some(true);
            if present {
                "yes".to_string()
            } else {
                "no".to_string()
            }
        }
        "witness_reason" => row
            .get("same_shape_kernel_constructor")
            .and_then(|s| get_str(s, "reason"))
            .unwrap_or("")
            .to_string(),
        _ => String::new(),
    }
}

pub fn serialize(document: &J) -> (String, String) {
    let json_text = format!("{}\n", document.dumps_pretty(2, true, true));
    let mut records: Vec<Vec<String>> = Vec::new();
    records.push(CSV_COLUMNS.iter().map(|c| (*c).to_string()).collect());
    if let Some(rows) = document.get("rows").and_then(J::as_arr) {
        for row in rows {
            let plan = row.get("decoded_plan").cloned().unwrap_or(J::Null);
            let values: Vec<String> = CSV_COLUMNS
                .iter()
                .map(|key| csv_value(row, &plan, key))
                .collect();
            records.push(values);
        }
    }
    let csv_text = csv::write_records(&records);
    (json_text, csv_text)
}

pub fn build_classification_cli(variant: Variant, argv: &[String]) -> i32 {
    let root = repo_root();
    let mut check = false;
    for arg in argv {
        match arg.as_str() {
            "-h" | "--help" => {
                println!("usage: classify_montmul_rows.py [-h] [--check]");
                return 0;
            }
            "--check" => check = true,
            other => {
                eprintln!("classify_montmul_rows.py: error: unrecognized arguments: {other}");
                return 2;
            }
        }
    }
    let document = match build_classification(&root, variant, None) {
        Ok(v) => v,
        Err(error) => {
            eprintln!("{error}");
            return 1;
        }
    };
    let (json_text, csv_text) = serialize(&document);
    let json_sha = sha256_bytes(json_text.as_bytes());
    let csv_sha = sha256_bytes(csv_text.as_bytes());
    let paths = Paths::for_variant(&root, variant);
    if check {
        let mut ok = true;
        let json_matches = fs::read_to_string(&paths.json_out)
            .map(|t| t == json_text)
            .unwrap_or(false);
        if !json_matches {
            println!("classification.json mismatch (fresh sha256={json_sha})");
            ok = false;
        }
        let csv_matches = fs::read_to_string(&paths.csv_out)
            .map(|t| t == csv_text)
            .unwrap_or(false);
        if !csv_matches {
            println!("classification.csv mismatch (fresh sha256={csv_sha})");
            ok = false;
        }
        let rows = document
            .get("rows")
            .and_then(J::as_arr)
            .map(|a| a.len())
            .unwrap_or(0);
        println!("check={} rows={rows}", if ok { "ok" } else { "fail" });
        return if ok { 0 } else { 1 };
    }
    if let Err(error) = fs::write(&paths.json_out, json_text.as_bytes()) {
        eprintln!("{error}");
        return 1;
    }
    if let Err(error) = fs::write(&paths.csv_out, csv_text.as_bytes()) {
        eprintln!("{error}");
        return 1;
    }
    println!("wrote {} sha256={json_sha}", rel(&root, &paths.json_out));
    println!("wrote {} sha256={csv_sha}", rel(&root, &paths.csv_out));
    let rows = document
        .get("rows")
        .and_then(J::as_arr)
        .map(|a| a.len())
        .unwrap_or(0);
    let scope = document.get("scope").cloned().unwrap_or(J::Null);
    println!(
        "rows={rows} emitted={} guard_refused={} outcome={}",
        get_i64(&scope, "emitted").unwrap_or(0),
        get_i64(&scope, "guard_refused").unwrap_or(0),
        get_str(&document, "outcome").unwrap_or("")
    );
    let counts = document.get("counts").cloned().unwrap_or(J::Null);
    let print_map = |title: &str, key: &str| {
        println!("{title}:");
        if let Some(members) = counts.get(key).and_then(J::as_obj) {
            for (k, v) in members {
                println!("  {k}: {}", v.py_str());
            }
        }
    };
    print_map("refusal_classes", "by_refusal_class");
    print_map("refusal_tokens", "by_refusal_token");
    print_map("decoded_idioms", "by_decoded_idiom");
    println!(
        "dev_shape_matches={} same_shape_kernel_constructor_true={}",
        get_i64(&counts, "dev_shape_matches").unwrap_or(0),
        get_i64(&counts, "same_shape_kernel_constructor_true").unwrap_or(0)
    );
    let _ = py_round(0.0, 2);
    0
}

#[allow(dead_code)]
fn _unused_validate() {
    validate_dev_line_unused();
    let _ = resolve_path(Path::new("."));
}
