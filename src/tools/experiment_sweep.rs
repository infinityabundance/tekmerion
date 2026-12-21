//! Shared native sweep engine for the XCII.533 / XCII.534 / XCII.548
//! sequential sealed-kernel sweeps (T11.131.7f).
//!
//! Parses sealed-capture output, orders the plan, runs one capped variant at a
//! time (no parallel HOL), appends rows immediately and writes the
//! per-experiment variant manifest. The sweeps are never run un-capped by the
//! Rust tool: the subprocess command matches the Python prototype's
//! `tools/cap.sh` invocation exactly.

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Instant;

use crate::tools::experiment_identity::{self, resolve_path};
use crate::tools::measurement_util::py_round;
use crate::tools::py_json::{self, ParseOptions, J};
use crate::tools::sha256;

pub const TASK: &str = "x86.bignum_madd.BIGNUM_MADD_CORRECT";
pub const ARCH: &str = "x86";
pub const CAP: &str = "3G";
pub const TIMEOUT: &str = "900";
pub const LIBRARY: &str = ".bench/xcii34/gen";

pub fn abbrev(op: &str) -> &'static str {
    match op {
        "register_permutation" => "reg",
        "schedule_reordering" => "sched",
        "instruction_substitution" => "subst",
        _ => "",
    }
}

pub struct SweepConfig {
    pub bench_rel: &'static str,
    pub freeze_file: &'static str,
    pub generator_manifest_default: &'static str,
    pub results_default: &'static str,
    pub write_manifest_default: &'static str,
    pub deliverable: &'static str,
    pub seeds_note: &'static str,
    pub operators: &'static [&'static str],
    pub default_max: usize,
    pub default_order: &'static str,
    pub default_timebox: &'static str,
    pub include_dedupe: bool,
    pub include_transcript_sha: bool,
    pub reject_blended: bool,
    pub print_experiment_id: bool,
    pub supports_round_robin: bool,
    pub extra_freeze_line: bool,
}

pub const CONFIG_533: SweepConfig = SweepConfig {
    bench_rel: ".bench/xcii533",
    freeze_file: "research/experiments/xcii533/sweep-freeze.json",
    generator_manifest_default: ".bench/xcii533/generator-manifest.json",
    results_default: ".bench/xcii533/results.jsonl",
    write_manifest_default: "research/experiments/xcii533/variant-manifest.json",
    deliverable: "T11.91.1",
    seeds_note: "held out from the XCII.464 development seeds {464, 4641, 4661}",
    operators: &[
        "register_permutation",
        "schedule_reordering",
        "instruction_substitution",
    ],
    default_max: 150,
    default_order: "round-robin",
    default_timebox: "",
    include_dedupe: false,
    include_transcript_sha: false,
    reject_blended: true,
    print_experiment_id: false,
    supports_round_robin: true,
    extra_freeze_line: false,
};

pub const CONFIG_534: SweepConfig = SweepConfig {
    bench_rel: ".bench/xcii534",
    freeze_file: "research/experiments/xcii534/sweep-freeze.json",
    generator_manifest_default: "research/experiments/xcii534/generator-manifest.json",
    results_default: ".bench/xcii534/results.jsonl",
    write_manifest_default: "research/experiments/xcii534/variant-manifest.json",
    deliverable: "T11.92.12",
    seeds_note: "held-out seed 5334; 5332 is now a development seed",
    operators: &["schedule_reordering"],
    default_max: 50,
    default_order: "round-robin",
    default_timebox: "",
    include_dedupe: true,
    include_transcript_sha: true,
    reject_blended: false,
    print_experiment_id: false,
    supports_round_robin: true,
    extra_freeze_line: false,
};

pub const CONFIG_548: SweepConfig = SweepConfig {
    bench_rel: ".bench/xcii548",
    freeze_file: "research/experiments/xcii548/sweep-freeze.json",
    generator_manifest_default: "research/experiments/xcii548/generator-manifest.json",
    results_default: ".bench/xcii548/results.jsonl",
    write_manifest_default: "research/experiments/xcii548/variant-manifest.json",
    deliverable: "T11.93.1",
    seeds_note: "single-engine held-out run: register 5334, schedule 5335, substitution 5336",
    operators: &[
        "schedule_reordering",
        "instruction_substitution",
        "register_permutation",
    ],
    default_max: 10000,
    default_order: "operator-prefix",
    default_timebox: "150min",
    include_dedupe: true,
    include_transcript_sha: true,
    reject_blended: false,
    print_experiment_id: true,
    supports_round_robin: false,
    extra_freeze_line: true,
};

pub fn sha256_file(path: &Path) -> Result<String, String> {
    sha256::hex_file(path)
}

pub fn rel(root: &Path, path: &Path) -> String {
    let resolved = resolve_path(path);
    let root_resolved = resolve_path(root);
    match resolved.strip_prefix(&root_resolved) {
        Ok(rest) => rest.to_string_lossy().replace('\\', "/"),
        Err(_) => path.to_string_lossy().into_owned(),
    }
}

fn join_root(root: &Path, value: &str) -> PathBuf {
    let path = Path::new(value);
    if path.is_absolute() {
        path.to_path_buf()
    } else {
        root.join(path)
    }
}

fn truthy(value: &J) -> bool {
    match value {
        J::Null => false,
        J::Bool(b) => *b,
        J::Int(i) => *i != 0,
        J::UInt(u) => *u != 0,
        J::BigInt(t) => t != "0",
        J::Float(f) => *f != 0.0,
        J::Str(s) => !s.is_empty(),
        J::Arr(a) => !a.is_empty(),
        J::Obj(o) => !o.is_empty(),
        J::IntKeyObj(o) => !o.is_empty(),
    }
}

#[derive(Clone, Debug)]
pub struct PlanItem {
    pub operator: String,
    pub index: i64,
    pub seed: J,
    pub object: J,
    pub object_sha256: J,
    pub object_bytes: J,
    pub query: J,
    pub query_sha256: J,
    pub query_equals_frozen: J,
    pub answer: J,
    pub answer_sha256: J,
    pub answer_bytes: J,
    pub emitted: bool,
}

impl PlanItem {
    pub fn as_json(&self) -> J {
        J::obj(vec![
            ("operator", J::str(&self.operator)),
            ("index", J::int(self.index)),
            ("seed", self.seed.clone()),
            ("object", self.object.clone()),
            ("object_sha256", self.object_sha256.clone()),
            ("object_bytes", self.object_bytes.clone()),
            ("query", self.query.clone()),
            ("query_sha256", self.query_sha256.clone()),
            ("query_equals_frozen", self.query_equals_frozen.clone()),
            ("answer", self.answer.clone()),
            ("answer_sha256", self.answer_sha256.clone()),
            ("answer_bytes", self.answer_bytes.clone()),
            ("emitted", J::bool(self.emitted)),
        ])
    }
}

fn get_or_null(obj: &J, key: &str) -> J {
    obj.get(key).cloned().unwrap_or(J::Null)
}

/// Load the generator manifest and flatten its plan.
pub fn load_plan(
    generator_manifest: &Path,
    operators: &[&str],
) -> Result<(J, Vec<PlanItem>), String> {
    let text = fs::read_to_string(generator_manifest)
        .map_err(|error| format!("cannot read {}: {error}", generator_manifest.display()))?;
    let data = py_json::parse(&text, ParseOptions::relaxed())
        .map_err(|error| format!("{}: {error:?}", generator_manifest.display()))?;
    let mut plan = Vec::new();
    for op in operators {
        let block = data
            .get("operators")
            .and_then(|ops| ops.get(op))
            .ok_or_else(|| format!("generator manifest missing operator {op}"))?;
        let results = block
            .get("arms")
            .and_then(|arms| arms.get("generated_query"))
            .and_then(|arm| arm.get("results"))
            .and_then(J::as_arr)
            .unwrap_or(&[]);
        let mut result_map: Vec<(i64, &J)> = Vec::new();
        for result in results {
            if let Some(index) = result.get("index").and_then(J::as_i64) {
                if let Some(existing) = result_map.iter_mut().find(|(idx, _)| *idx == index) {
                    existing.1 = result;
                } else {
                    result_map.push((index, result));
                }
            }
        }
        let seed = data
            .get("seeds")
            .and_then(|seeds| seeds.get(op))
            .cloned()
            .unwrap_or(J::Null);
        let variants = block.get("variants").and_then(J::as_arr).unwrap_or(&[]);
        for variant in variants {
            let index = variant.get("index").and_then(J::as_i64).unwrap_or(0);
            let result = result_map
                .iter()
                .find(|(idx, _)| *idx == index)
                .map(|(_, value)| *value);
            let empty = J::Obj(Vec::new());
            let result_ref = result.unwrap_or(&empty);
            let emitter_rc = result_ref.get("emitter_rc");
            let emitted = matches!(emitter_rc, Some(J::Int(0)));
            plan.push(PlanItem {
                operator: (*op).to_string(),
                index,
                seed: seed.clone(),
                object: get_or_null(variant, "object"),
                object_sha256: get_or_null(variant, "object_sha256"),
                object_bytes: get_or_null(variant, "object_bytes"),
                query: get_or_null(variant, "generated_query"),
                query_sha256: get_or_null(variant, "generated_query_sha256"),
                query_equals_frozen: get_or_null(variant, "generated_query_equals_frozen"),
                answer: get_or_null(result_ref, "answer"),
                answer_sha256: get_or_null(result_ref, "answer_sha256"),
                answer_bytes: get_or_null(result_ref, "answer_bytes"),
                emitted,
            });
        }
    }
    Ok((data, plan))
}

pub fn round_robin(plan: &[PlanItem], operators: &[&str]) -> Vec<PlanItem> {
    let mut ordered = Vec::new();
    let maximum = operators
        .iter()
        .map(|op| plan.iter().filter(|p| p.operator == *op).count())
        .max()
        .unwrap_or(0);
    for row in 0..maximum {
        for op in operators {
            for item in plan {
                if item.operator == *op && item.index == row as i64 {
                    ordered.push(item.clone());
                }
            }
        }
    }
    ordered
}

pub fn operator_prefix(plan: &[PlanItem], operators: &[&str]) -> Vec<PlanItem> {
    let mut ordered = plan.to_vec();
    ordered.sort_by_key(|p| {
        let position = operators
            .iter()
            .position(|op| *op == p.operator)
            .unwrap_or(usize::MAX);
        (position, p.index)
    });
    ordered
}

pub fn available_gib() -> Option<f64> {
    let text = fs::read_to_string("/proc/meminfo").ok()?;
    for line in text.lines() {
        if line.starts_with("MemAvailable:") {
            let mut parts = line.split_whitespace();
            let _ = parts.next();
            let value = parts.next()?.parse::<i64>().ok()?;
            return Some(value as f64 / (1024.0 * 1024.0));
        }
    }
    None
}

fn is_word(ch: char) -> bool {
    ch.is_alphanumeric() || ch == '_'
}

fn extract_fields(text: &str) -> Vec<(String, String)> {
    let chars: Vec<char> = text.chars().collect();
    let mut out: Vec<(String, String)> = Vec::new();
    let mut i = 0usize;
    while i < chars.len() {
        if is_word(chars[i]) {
            let start_word = i;
            while i < chars.len() && is_word(chars[i]) {
                i += 1;
            }
            let key: String = chars[start_word..i].iter().collect();
            if i < chars.len() && chars[i] == '=' {
                let value_start = i + 1;
                let mut j = value_start;
                while j < chars.len() && !chars[j].is_whitespace() {
                    j += 1;
                }
                if j > value_start {
                    let value: String = chars[value_start..j].iter().collect();
                    if let Some(existing) = out.iter_mut().find(|(k, _)| *k == key) {
                        existing.1 = value;
                    } else {
                        out.push((key, value));
                    }
                    i = j;
                }
            }
            continue;
        }
        i += 1;
    }
    out
}

fn field_lookup(fields: &[(String, String)], key: &str) -> J {
    fields
        .iter()
        .find(|(k, _)| k == key)
        .map(|(_, v)| J::str(v))
        .unwrap_or(J::Null)
}

fn find_verdict_line(text: &str) -> Option<(String, String)> {
    let marker = "===VERDICT===";
    for line in text.split('\n') {
        if let Some(rest) = line.strip_prefix(marker) {
            let mut chars = rest.chars();
            let first = chars.next();
            if first.map(|c| c.is_whitespace()).unwrap_or(false) {
                let group1 = rest.trim_start_matches(|c: char| c.is_whitespace());
                let full = line.trim().to_string();
                return Some((full, group1.to_string()));
            }
        }
    }
    None
}

fn find_cap_lines(text: &str) -> Vec<String> {
    text.split('\n')
        .filter(|line| line.starts_with("cap.sh:"))
        .map(|line| line.to_string())
        .collect()
}

fn find_reject(text: &str) -> Option<String> {
    let marker = "Rejection:";
    let chars: Vec<char> = text.chars().collect();
    let mut i = 0usize;
    while i < chars.len() {
        let at_line_start = i == 0 || chars[i - 1] == '\n';
        if at_line_start {
            let rest: String = chars[i..].iter().collect();
            if rest.starts_with(marker) {
                let mut j = i + marker.len();
                while j < chars.len() && chars[j].is_whitespace() {
                    j += 1;
                }
                let start = j;
                while j < chars.len() && is_word(chars[j]) {
                    j += 1;
                }
                if j > start {
                    return Some(chars[start..j].iter().collect());
                }
            }
        }
        i += 1;
    }
    None
}

/// Parse a sealed-capture combined output.
pub fn parse_output(text: &str) -> J {
    let mut split = text.splitn(2, "===EXEC CTOR===");
    let kernel_part = split.next().unwrap_or("");
    let adjudication_part = split.next().unwrap_or("");

    let verdict_match = find_verdict_line(kernel_part);
    let verdict = verdict_match
        .as_ref()
        .map(|(full, _)| J::str(full))
        .unwrap_or(J::Null);
    let fields = verdict_match
        .as_ref()
        .map(|(_, group)| extract_fields(group))
        .unwrap_or_default();

    let kernel_caps = find_cap_lines(kernel_part);
    let outer_caps = find_cap_lines(adjudication_part);
    let kernel_cap = kernel_caps.last().cloned();
    let outer_cap = outer_caps.last().cloned();

    let mut kernel_rc: Option<i64> = None;
    if let Some(line) = &kernel_cap {
        if let Some(position) = line.find("rc=") {
            let rest = &line[position + 3..];
            let digits: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
            if !digits.is_empty() {
                kernel_rc = digits.parse::<i64>().ok();
            }
        }
    }

    let closed = kernel_part.contains("===CLOSED===");
    let residual_marker = kernel_part.contains("===RESIDUAL===");
    let tactic_exception = kernel_part.contains("===TACTIC EXCEPTION===");

    let admission = if text.contains("sealed: ADMITTED") {
        "Admitted".to_string()
    } else if let Some(reject) = find_reject(adjudication_part) {
        reject
    } else if text.contains("sealed: REFUSED") {
        "refused-other".to_string()
    } else {
        "not-adjudicated".to_string()
    };

    J::obj(vec![
        ("verdict_line", verdict),
        ("status", field_lookup(&fields, "status")),
        ("hyp", field_lookup(&fields, "hyp")),
        ("frees", field_lookup(&fields, "frees")),
        ("axiom_mask", field_lookup(&fields, "axiom_mask")),
        (
            "conclusion_sha256",
            field_lookup(&fields, "conclusion_sha256"),
        ),
        (
            "verdict_object_sha256",
            field_lookup(&fields, "object_sha256"),
        ),
        ("closed", J::bool(closed)),
        ("residual_marker", J::bool(residual_marker)),
        ("tactic_exception", J::bool(tactic_exception)),
        ("kernel_cap_line", kernel_cap.map(J::str).unwrap_or(J::Null)),
        ("outer_cap_line", outer_cap.map(J::str).unwrap_or(J::Null)),
        ("kernel_rc", kernel_rc.map(J::int).unwrap_or(J::Null)),
        ("admission_class", J::str(admission)),
    ])
}

/// Run one variant through the capped sealed-capture command.
pub fn run_one(
    config: &SweepConfig,
    item: &PlanItem,
    log_dir: &Path,
    root: &Path,
) -> (J, f64, bool) {
    let short = abbrev(&item.operator);
    let workdir_raw = root
        .join(config.bench_rel)
        .join(format!("sealed_{short}_{:03}", item.index));
    let workdir = resolve_path(&workdir_raw);
    let _ = fs::create_dir_all(&workdir);
    let log_path = log_dir.join(format!("kernel_{short}_{:03}.log", item.index));

    if !item.emitted {
        return (
            J::obj(vec![
                ("kernel_status", J::str("not-emitted")),
                (
                    "note",
                    J::str("generator refused the generated-query emission; no answer to check"),
                ),
            ]),
            0.0,
            false,
        );
    }

    let query = item.query.as_str().unwrap_or("");
    let object = item.object.as_str().unwrap_or("");
    let answer = item.answer.as_str().unwrap_or("");
    let started = Instant::now();
    let output = Command::new("tools/cap.sh")
        .arg("--timeout")
        .arg(TIMEOUT)
        .arg(CAP)
        .arg("--")
        .arg("tools/sealed_capture.sh")
        .arg("--task")
        .arg(TASK)
        .arg("--arch")
        .arg(ARCH)
        .arg("--statement")
        .arg(query)
        .arg("--library-dir")
        .arg(LIBRARY)
        .arg("--object")
        .arg(object)
        .arg("--answer")
        .arg(answer)
        .arg("--exec-ctor")
        .arg("X86_MK_CORE_EXEC_RULE")
        .arg("--cap")
        .arg(CAP)
        .arg("--timeout")
        .arg(TIMEOUT)
        .arg("--workdir")
        .arg(&workdir)
        .current_dir(root)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output();
    let elapsed = started.elapsed().as_secs_f64();
    let (rc, combined) = match output {
        Ok(output) => {
            let rc = output.status.code().unwrap_or(-1);
            let combined = format!(
                "{}{}",
                String::from_utf8_lossy(&output.stdout),
                String::from_utf8_lossy(&output.stderr)
            );
            (rc, combined)
        }
        Err(error) => (-1, format!("{error}")),
    };
    let _ = fs::write(&log_path, &combined);

    let mut parsed = parse_output(&combined);
    parsed.insert("sealed_rc", J::int(rc as i64));
    parsed.insert("elapsed_s", J::Float(py_round(elapsed, 1)));
    parsed.insert("log", J::str(rel(root, &log_path)));
    parsed.insert("workdir", J::str(rel(root, &workdir)));

    let verdict_present = parsed.get("verdict_line").map(truthy).unwrap_or(false);
    let status = if verdict_present {
        parsed
            .get("status")
            .and_then(J::as_str)
            .filter(|s| !s.is_empty())
            .unwrap_or("verdict-no-status")
            .to_string()
    } else if combined.contains("cap.sh: TIMEOUT") || rc == 124 {
        "capped".to_string()
    } else if parsed
        .get("tactic_exception")
        .and_then(J::as_bool)
        .unwrap_or(false)
    {
        "tactic-failed".to_string()
    } else {
        "no-verdict".to_string()
    };
    parsed.insert("kernel_status", J::str(&status));
    let infra = status == "capped"
        || status == "no-verdict"
        || rc == 124
        || rc == 127
        || combined.contains("COMPILE FAILED")
        || combined.contains("LINK FAILED");
    (parsed, elapsed, infra)
}

fn empty_counts_entry() -> J {
    J::obj(vec![
        ("total", J::int(0)),
        ("checked", J::int(0)),
        ("refused", J::int(0)),
        ("crashed", J::int(0)),
        ("not_run", J::int(0)),
    ])
}

fn count_add(entry: &mut J, key: &str, delta: i64) {
    if let Some(current) = entry.get(key).and_then(J::as_i64) {
        entry.insert(key, J::int(current + delta));
    }
}

/// Write the per-experiment variant manifest.
pub fn write_manifest(
    config: &SweepConfig,
    path: &Path,
    generator_manifest: &Path,
    generator_data: &J,
    plan: &[PlanItem],
    rows: &[J],
    stop: &str,
    root: &Path,
) -> Result<J, String> {
    let freeze_path = root.join(config.freeze_file);
    let freeze_doc = if freeze_path.is_file() {
        let text = fs::read_to_string(&freeze_path)
            .map_err(|error| format!("cannot read {}: {error}", freeze_path.display()))?;
        py_json::parse(&text, ParseOptions::relaxed())
            .map_err(|error| format!("{}: {error:?}", freeze_path.display()))?
    } else {
        J::Obj(Vec::new())
    };
    let freeze_nonempty = match &freeze_doc {
        J::Obj(members) => !members.is_empty(),
        _ => false,
    };
    let experiment_id = freeze_doc.get("experiment_id").cloned().unwrap_or(J::Null);

    let mut entries: Vec<J> = Vec::new();
    let mut counts: Vec<(String, J)> = config
        .operators
        .iter()
        .map(|op| ((*op).to_string(), empty_counts_entry()))
        .collect();

    for item in plan {
        let row = rows
            .iter()
            .find(|r| {
                r.get("operator").and_then(J::as_str) == Some(item.operator.as_str())
                    && r.get("index").and_then(J::as_i64) == Some(item.index)
            })
            .cloned()
            .unwrap_or_else(|| J::Obj(Vec::new()));
        let status = row
            .get("kernel_status")
            .and_then(J::as_str)
            .unwrap_or("not-run")
            .to_string();
        let transcript_sha = if config.include_transcript_sha {
            if let Some(log_rel) = row.get("log").and_then(J::as_str) {
                if !log_rel.is_empty() {
                    let log_path = join_root(root, log_rel);
                    if log_path.is_file() {
                        J::str(sha256_file(&log_path).unwrap_or_default())
                    } else {
                        J::Null
                    }
                } else {
                    J::Null
                }
            } else {
                J::Null
            }
        } else {
            J::Null
        };
        let verdict_line = row.get("verdict_line").cloned().unwrap_or(J::Null);
        let mut entry_members: Vec<(String, J)> = vec![
            ("operator".to_string(), J::str(&item.operator)),
            ("index".to_string(), J::int(item.index)),
            ("experiment_id".to_string(), experiment_id.clone()),
            ("seed".to_string(), item.seed.clone()),
            ("object_path".to_string(), item.object.clone()),
            ("object_sha256".to_string(), item.object_sha256.clone()),
            ("object_bytes".to_string(), item.object_bytes.clone()),
            ("query_path".to_string(), item.query.clone()),
            ("query_sha256".to_string(), item.query_sha256.clone()),
            (
                "query_equals_frozen".to_string(),
                item.query_equals_frozen.clone(),
            ),
            ("answer_path".to_string(), item.answer.clone()),
            ("answer_sha256".to_string(), item.answer_sha256.clone()),
            ("answer_bytes".to_string(), item.answer_bytes.clone()),
            ("kernel_status".to_string(), J::str(&status)),
            (
                "closed".to_string(),
                row.get("closed").cloned().unwrap_or(J::Null),
            ),
            (
                "hyp".to_string(),
                row.get("hyp").cloned().unwrap_or(J::Null),
            ),
            (
                "frees".to_string(),
                row.get("frees").cloned().unwrap_or(J::Null),
            ),
            (
                "axiom_mask".to_string(),
                row.get("axiom_mask").cloned().unwrap_or(J::Null),
            ),
            (
                "conclusion_sha256".to_string(),
                row.get("conclusion_sha256").cloned().unwrap_or(J::Null),
            ),
            (
                "verdict_object_sha256".to_string(),
                row.get("verdict_object_sha256").cloned().unwrap_or(J::Null),
            ),
            ("verdict_line".to_string(), verdict_line.clone()),
            (
                "admission_class".to_string(),
                row.get("admission_class").cloned().unwrap_or(J::Null),
            ),
            (
                "sealed_rc".to_string(),
                row.get("sealed_rc").cloned().unwrap_or(J::Null),
            ),
            (
                "kernel_rc".to_string(),
                row.get("kernel_rc").cloned().unwrap_or(J::Null),
            ),
            (
                "kernel_cap_line".to_string(),
                row.get("kernel_cap_line").cloned().unwrap_or(J::Null),
            ),
            (
                "outer_cap_line".to_string(),
                row.get("outer_cap_line").cloned().unwrap_or(J::Null),
            ),
            (
                "elapsed_s".to_string(),
                row.get("elapsed_s").cloned().unwrap_or(J::Null),
            ),
            (
                "log".to_string(),
                row.get("log").cloned().unwrap_or(J::Null),
            ),
        ];
        if config.include_transcript_sha {
            entry_members.push(("transcript_sha256".to_string(), transcript_sha));
        }
        entry_members.push((
            "workdir".to_string(),
            row.get("workdir").cloned().unwrap_or(J::Null),
        ));
        if status == "not-run" {
            entry_members.push(("note".to_string(), J::str(stop)));
        }
        let entry = J::obj(entry_members);

        if let Some((_, counter)) = counts.iter_mut().find(|(op, _)| *op == item.operator) {
            if status == "checked" {
                count_add(counter, "checked", 1);
            } else if status == "not-run" {
                count_add(counter, "not_run", 1);
            } else if status == "tactic-failed" || truthy(&verdict_line) {
                count_add(counter, "refused", 1);
            } else {
                count_add(counter, "crashed", 1);
            }
            count_add(counter, "total", 1);
        }
        entries.push(entry);
    }

    let mut manifest_members: Vec<(String, J)> = vec![
        ("manifest".to_string(), J::str(rel(root, path))),
        ("deliverable".to_string(), J::str(config.deliverable)),
        (
            "experiment".to_string(),
            generator_data.get("experiment").cloned().unwrap_or(J::Null),
        ),
        ("experiment_id".to_string(), experiment_id),
        (
            "source_generator_manifest".to_string(),
            J::str(rel(root, generator_manifest)),
        ),
        (
            "source_generator_manifest_sha256".to_string(),
            J::str(sha256_file(generator_manifest)?),
        ),
        (
            "seeds".to_string(),
            generator_data.get("seeds").cloned().unwrap_or(J::Null),
        ),
        ("seeds_note".to_string(), J::str(config.seeds_note)),
    ];
    if config.include_dedupe {
        manifest_members.push((
            "dedupe".to_string(),
            generator_data.get("dedupe").cloned().unwrap_or(J::Null),
        ));
    }
    manifest_members.push((
        "baseline_original".to_string(),
        generator_data
            .get("baseline_original")
            .cloned()
            .unwrap_or(J::Null),
    ));
    manifest_members.push((
        "operators_order".to_string(),
        J::arr(config.operators.iter().map(|op| J::str(*op)).collect()),
    ));
    manifest_members.push(("counts".to_string(), J::obj(counts)));
    manifest_members.push(("stop".to_string(), J::str(stop)));
    manifest_members.push(("variants".to_string(), J::arr(entries)));
    if freeze_nonempty {
        manifest_members.push(("freeze_file".to_string(), J::str(config.freeze_file)));
        manifest_members.push(("freeze".to_string(), freeze_doc));
    }
    let manifest = J::obj(manifest_members);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .map_err(|error| format!("cannot create {}: {error}", parent.display()))?;
    }
    let text = format!("{}\n", manifest.dumps_pretty(2, false, true));
    fs::write(path, text).map_err(|error| format!("cannot write {}: {error}", path.display()))?;
    Ok(manifest)
}

fn parse_float(value: &str) -> Option<f64> {
    value.trim().parse::<f64>().ok()
}

fn parse_int(value: &str) -> Option<i64> {
    value.trim().parse::<i64>().ok()
}

struct SweepArgs {
    generator_manifest: String,
    results: String,
    write_manifest: String,
    deadline_epoch: f64,
    max: usize,
    reserve: f64,
    order: String,
    min_available_gib: f64,
    timebox: String,
    freeze_file: String,
}

fn parse_sweep_args(config: &SweepConfig, argv: &[String]) -> Result<SweepArgs, String> {
    let mut generator_manifest = config.generator_manifest_default.to_string();
    let mut results = config.results_default.to_string();
    let mut write_manifest = config.write_manifest_default.to_string();
    let mut deadline_epoch: Option<f64> = None;
    let mut max = config.default_max as i64;
    let mut reserve = 240.0f64;
    let mut order = config.default_order.to_string();
    let mut min_available_gib = 30.0f64;
    let mut timebox = config.default_timebox.to_string();
    let mut freeze_file = config.freeze_file.to_string();

    let mut i = 0usize;
    while i < argv.len() {
        let arg = &argv[i];
        let (name, inline) = match arg.split_once('=') {
            Some((name, value)) if name.starts_with("--") => {
                (name.to_string(), Some(value.to_string()))
            }
            _ => (arg.clone(), None),
        };
        let takes_value = matches!(
            name.as_str(),
            "--generator-manifest"
                | "--results"
                | "--write-manifest"
                | "--deadline-epoch"
                | "--max"
                | "--reserve"
                | "--order"
                | "--min-available-gib"
                | "--timebox"
                | "--freeze-file"
        );
        if !takes_value {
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
            "--generator-manifest" => generator_manifest = value,
            "--results" => results = value,
            "--write-manifest" => write_manifest = value,
            "--deadline-epoch" => {
                deadline_epoch = Some(parse_float(&value).ok_or_else(|| {
                    format!("argument --deadline-epoch: invalid float value: {value:?}")
                })?)
            }
            "--max" => {
                max = parse_int(&value)
                    .ok_or_else(|| format!("argument --max: invalid int value: {value:?}"))?
            }
            "--reserve" => {
                reserve = parse_float(&value)
                    .ok_or_else(|| format!("argument --reserve: invalid float value: {value:?}"))?
            }
            "--order" => order = value,
            "--min-available-gib" => {
                min_available_gib = parse_float(&value).ok_or_else(|| {
                    format!("argument --min-available-gib: invalid float value: {value:?}")
                })?
            }
            "--timebox" => timebox = value,
            "--freeze-file" => freeze_file = value,
            _ => unreachable!(),
        }
        i += 1;
    }
    let deadline_epoch = deadline_epoch
        .ok_or_else(|| "the following arguments are required: --deadline-epoch".to_string())?;
    if config.supports_round_robin && order != "round-robin" && order != "operator-prefix" {
        return Err(format!(
            "argument --order: invalid choice: {order:?} (choose from 'round-robin', 'operator-prefix')"
        ));
    }
    if max < 0 {
        return Err("argument --max: negative value".to_string());
    }
    Ok(SweepArgs {
        generator_manifest,
        results,
        write_manifest,
        deadline_epoch,
        max: max as usize,
        reserve,
        order,
        min_available_gib,
        timebox,
        freeze_file,
    })
}

/// Shared CLI entry point. `check_freeze` is the experiment-specific freeze
/// verifier (the XCII.533 verifier also accepts/validates blended records).
pub fn run_sweep_cli<F>(config: &SweepConfig, check_freeze: F, argv: &[String], root: &Path) -> i32
where
    F: Fn(&Path, &Path) -> Result<J, String>,
{
    let args = match parse_sweep_args(config, argv) {
        Ok(args) => args,
        Err(error) => {
            eprintln!("usage: run_sweep.py [-h] ...");
            eprintln!("run_sweep.py: error: {error}");
            return 2;
        }
    };

    let freeze_path = join_root(root, &args.freeze_file);
    let frozen = match check_freeze(&freeze_path, root) {
        Ok(value) => value,
        Err(error) => {
            eprintln!("sweep: REFUSING TO START: {error}");
            return 2;
        }
    };
    if config.reject_blended && frozen.get("blended").map(truthy).unwrap_or(false) {
        eprintln!(
            "sweep: REFUSING TO START: the freeze is a blended two-phase record; a fresh single-engine run needs a single-phase freeze (freeze_run.py --write)"
        );
        return 2;
    }
    let emitter = frozen
        .get("emitter_sha256")
        .and_then(J::as_str)
        .unwrap_or("");
    let pass_close = frozen
        .get("pass_close_sha256")
        .and_then(J::as_str)
        .unwrap_or("");
    let revision = frozen.get("git_revision").and_then(J::as_str).unwrap_or("");
    let short_emitter: String = emitter.chars().take(12).collect();
    let short_pass: String = pass_close.chars().take(12).collect();
    let short_rev: String = revision.chars().take(12).collect();
    if config.print_experiment_id {
        let experiment_id = frozen
            .get("experiment_id")
            .and_then(J::as_str)
            .unwrap_or("");
        println!(
            "sweep: freeze ok emitter={short_emitter}… pass_close={short_pass}… rev={short_rev} experiment_id={experiment_id}"
        );
    } else {
        println!(
            "sweep: freeze ok emitter={short_emitter}… pass_close={short_pass}… rev={short_rev}"
        );
    }

    let generator_manifest = join_root(root, &args.generator_manifest);
    let (generator_data, plan) = match load_plan(&generator_manifest, config.operators) {
        Ok(value) => value,
        Err(error) => {
            eprintln!("{error}");
            return 1;
        }
    };
    let ordered = if args.order == "round-robin" && config.supports_round_robin {
        round_robin(&plan, config.operators)
    } else {
        operator_prefix(&plan, config.operators)
    };

    let results_path = join_root(root, &args.results);
    if let Some(parent) = results_path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let mut done: BTreeSet<(String, i64)> = BTreeSet::new();
    let mut rows: Vec<J> = Vec::new();
    if results_path.is_file() {
        if let Ok(text) = fs::read_to_string(&results_path) {
            for line in text.lines() {
                if line.trim().is_empty() {
                    continue;
                }
                let mut row = match py_json::parse(line, ParseOptions::relaxed()) {
                    Ok(row) => row,
                    Err(error) => {
                        eprintln!("{error:?}");
                        return 1;
                    }
                };
                if row.get("kernel_status").and_then(J::as_str) == Some("no-verdict")
                    && row.get("tactic_exception").map(truthy).unwrap_or(false)
                {
                    row.insert("kernel_status", J::str("tactic-failed"));
                }
                let op = row
                    .get("operator")
                    .and_then(J::as_str)
                    .unwrap_or("")
                    .to_string();
                let index = row.get("index").and_then(J::as_i64).unwrap_or(0);
                done.insert((op, index));
                rows.push(row);
            }
        }
    }

    let log_dir = root.join(config.bench_rel).join("logs");
    let _ = fs::create_dir_all(&log_dir);

    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs_f64())
        .unwrap_or(0.0);
    println!(
        "sweep: {} variants, {} already recorded, deadline in {:.0}s",
        ordered.len(),
        done.len(),
        args.deadline_epoch - now
    );

    let manifest_path = join_root(root, &args.write_manifest);
    let mut consecutive_infra = 0usize;
    let mut stop = format!("wall-clock deadline reached ({})", args.timebox);
    for item in &ordered {
        let attempted_count = rows
            .iter()
            .filter(|r| r.get("kernel_status").and_then(J::as_str) != Some("not-run"))
            .count();
        if attempted_count >= args.max {
            stop = format!("--max {} reached", args.max);
            break;
        }
        if done.contains(&(item.operator.clone(), item.index)) {
            continue;
        }
        let current = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs_f64())
            .unwrap_or(0.0);
        let remaining = args.deadline_epoch - current;
        if remaining < args.reserve {
            stop = format!(
                "wall-clock deadline reached at {} index {:03} ({}); {:.0}s remained, below the {:.0}s reserve",
                item.operator, item.index, args.timebox, remaining, args.reserve
            );
            break;
        }
        if let Some(avail) = available_gib() {
            if avail < args.min_available_gib {
                stop = format!(
                    "available memory {:.1} GiB below {:.0} GiB at {} index {:03} ({})",
                    avail, args.min_available_gib, item.operator, item.index, args.timebox
                );
                break;
            }
        }

        let (parsed, elapsed, infra) = run_one(config, item, &log_dir, root);
        let mut row_members = vec![
            ("operator".to_string(), J::str(&item.operator)),
            ("index".to_string(), J::int(item.index)),
            ("seed".to_string(), item.seed.clone()),
        ];
        if let Some(members) = parsed.as_obj() {
            row_members.extend(members.iter().map(|(k, v)| (k.clone(), v.clone())));
        }
        let row = J::obj(row_members);
        if let Ok(mut handle) = fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&results_path)
        {
            use std::io::Write as _;
            let _ = writeln!(handle, "{}", row.dumps_default(false));
        }
        rows.push(row.clone());
        done.insert((item.operator.clone(), item.index));

        if let Err(error) = write_manifest(
            config,
            &manifest_path,
            &generator_manifest,
            &generator_data,
            &plan,
            &rows,
            &format!("in progress ({})", args.timebox),
            root,
        ) {
            eprintln!("{error}");
            return 1;
        }

        let status = row
            .get("kernel_status")
            .and_then(J::as_str)
            .unwrap_or("")
            .to_string();
        let hyp = row
            .get("hyp")
            .map(J::py_str)
            .unwrap_or_else(|| "None".to_string());
        let frees = row
            .get("frees")
            .map(J::py_str)
            .unwrap_or_else(|| "None".to_string());
        let mask = row
            .get("axiom_mask")
            .map(J::py_str)
            .unwrap_or_else(|| "None".to_string());
        let adm = row
            .get("admission_class")
            .map(J::py_str)
            .unwrap_or_else(|| "None".to_string());
        println!(
            "[{:3}/{}] {:<24} {:03} {:<12} hyp={} frees={} mask={} adm={} {:.1}s",
            rows.len(),
            ordered.len(),
            item.operator,
            item.index,
            status,
            hyp,
            frees,
            mask,
            adm,
            elapsed
        );

        if infra {
            consecutive_infra += 1;
            if consecutive_infra >= 3 {
                stop = format!(
                    "3 consecutive infrastructure failures; last was {} index {:03}",
                    item.operator, item.index
                );
                break;
            }
        } else {
            consecutive_infra = 0;
        }
    }

    let attempted: BTreeSet<(String, i64)> = rows
        .iter()
        .filter(|r| r.get("kernel_status").and_then(J::as_str) != Some("not-run"))
        .map(|r| {
            (
                r.get("operator")
                    .and_then(J::as_str)
                    .unwrap_or("")
                    .to_string(),
                r.get("index").and_then(J::as_i64).unwrap_or(0),
            )
        })
        .collect();
    if plan
        .iter()
        .all(|item| attempted.contains(&(item.operator.clone(), item.index)))
    {
        stop = format!(
            "completed all {} variants within the {} window",
            plan.len(),
            args.timebox
        );
    }

    let manifest = match write_manifest(
        config,
        &manifest_path,
        &generator_manifest,
        &generator_data,
        &plan,
        &rows,
        &stop,
        root,
    ) {
        Ok(value) => value,
        Err(error) => {
            eprintln!("{error}");
            return 1;
        }
    };
    let counts = manifest.get("counts").cloned().unwrap_or(J::Null);
    println!("counts: {}", counts.dumps_default(false));
    println!("stop: {stop}");
    println!("manifest: {}", args.write_manifest);

    match check_freeze(&freeze_path, root) {
        Ok(_) => {
            println!("freeze: unchanged after run");
            0
        }
        Err(error) => {
            eprintln!("sweep: FREEZE CHANGED DURING RUN: {error}");
            eprintln!("manifest still written: {}", args.write_manifest);
            3
        }
    }
}

pub fn read_json_line(line: &str) -> Result<J, String> {
    py_json::parse(line, ParseOptions::relaxed()).map_err(|error| format!("{error:?}"))
}

pub fn read_json_file(path: &Path) -> Result<J, String> {
    let text = fs::read_to_string(path)
        .map_err(|error| format!("cannot read {}: {error}", path.display()))?;
    py_json::parse(&text, ParseOptions::relaxed())
        .map_err(|error| format!("{}: {error:?}", path.display()))
}

pub fn write_json_pretty(path: &Path, value: &J) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .map_err(|error| format!("cannot create {}: {error}", parent.display()))?;
    }
    let text = format!("{}\n", value.dumps_pretty(2, false, true));
    fs::write(path, text).map_err(|error| format!("cannot write {}: {error}", path.display()))
}

pub fn resolve_root(root: &Path) -> PathBuf {
    experiment_identity::resolve_path(root)
}
