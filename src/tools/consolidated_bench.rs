//! Consolidated-system benchmark harness against the retained Python
//! prototypes (T11.132.7). **Measurement tooling, not on the verdict path.**
//!
//! Every measured command runs sequentially through `tools/cap.sh`
//! (`--timeout`, explicit memory cap) and is bounded to non-mutating recorded
//! workloads. Python and native receive matched inputs and output paths; the
//! harness compares exit codes, stdout, stderr and generated artifacts. Raw
//! per-run measurements, equivalence outputs and command lines are written
//! under the requested raw directory.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

use crate::tools::json::{self, Json};
use crate::tools::oracle_parity::DECISION_FIELDS;
use crate::tools::python_runtime_gate;
use crate::tools::schema_validate;
use crate::tools::sha256;

pub const SCHEMA: &str = "tekmerion.consolidated-benchmark/1";
pub const TASK: &str = "T11.132.7";
pub const DEFAULT_REPORT_JSON: &str = "research/receipts/t11_132_7-consolidated-benchmark.json";
pub const DEFAULT_REPORT_MD: &str = "research/receipts/t11_132_7-consolidated-benchmark.md";
pub const DEFAULT_RAW_DIR: &str = "research/receipts/t11_132_7-measurements";
pub const SCHEMA_PATH: &str = "schemas/tekmerion.consolidated-benchmark.v1.json";

#[derive(Clone, Copy, PartialEq, Eq)]
enum ComparisonKind {
    ByteIdentical,
    RedteamCanonical,
}

#[derive(Clone, Copy)]
enum OutputKind {
    SealedReport,
    SelfContainmentWrite,
    SelectTargets,
    ClassifyStrata,
    ReservePopulationsLive,
    Redteam,
}

struct Workload {
    id: &'static str,
    tool: &'static str,
    description: &'static str,
    inputs: &'static [&'static str],
    output: OutputKind,
    comparison: ComparisonKind,
    notes: &'static str,
}

const WORKLOADS: &[Workload] = &[
    Workload {
        id: "sealed_report",
        tool: "sealed_report",
        description: "deterministic sealed-population JSON and Markdown report over committed sealed results",
        inputs: &[
            "research/axis-a/sealed-results.csv",
            "research/axis-a/sealed-results-population2.csv",
            "research/axis-a/sealed-results-population2-sealedguard2.csv",
            "research/axis-a/sealed-refusals.json",
            "research/sealed/population2/sealed-refusals-sealedguard2.json",
            "research/axis-a/coverage.csv",
        ],
        output: OutputKind::SealedReport,
        comparison: ComparisonKind::ByteIdentical,
        notes: "same temporary output paths; JSON and Markdown compared byte-for-byte",
    },
    Workload {
        id: "self_containment_status",
        tool: "self_containment_status",
        description: "full self-containment admission status JSON and Markdown over all official_accepted rows",
        inputs: &[
            "research/axis-a/coverage.csv",
            "research/axis-a/answer-self-containment.json",
            "tools/answer_self_containment_allowlist.json",
        ],
        output: OutputKind::SelfContainmentWrite,
        comparison: ComparisonKind::ByteIdentical,
        notes: "reads no answer text; same temporary output paths",
    },
    Workload {
        id: "select_sealed_targets",
        tool: "select_sealed_targets",
        description: "deterministic 12-target sealed selection from the committed Axis A ledger and freeze-epoch evidence",
        inputs: &[
            "research/axis-a/coverage.csv",
            "research/sealed/coverage-at-freeze.csv",
            "research/sealed/freeze-epoch-evidence.json",
            "research/sealed/proof-spec-digests.json",
            "research/sealed/targets.json",
        ],
        output: OutputKind::SelectTargets,
        comparison: ComparisonKind::ByteIdentical,
        notes: "selection artifact compared byte-for-byte",
    },
    Workload {
        id: "classify_sealed_targets",
        tool: "classify_sealed_targets",
        description: "object-code-only stratification of the 12 frozen sealed targets",
        inputs: &["research/sealed/targets.json"],
        output: OutputKind::ClassifyStrata,
        comparison: ComparisonKind::ByteIdentical,
        notes: "uses committed object files and llvm-objdump; never proof files",
    },
    Workload {
        id: "reserve_populations_live",
        tool: "reserve_populations",
        description: "v4 reserve eligibility re-derivation over the live 33-id contract universe",
        inputs: &[
            "research/axis-a/reserve-shape-witnesses.json",
            "research/axis-a/reserve-target-contracts-v4.json",
            "research/sealed/reserve-populations-v4.json",
            "research/experiments/xcii678/reserve-classification.json",
            "research/axis-a/sealed-reserve.json",
            "research/axis-a/sealed-reserve-spent.json",
        ],
        output: OutputKind::ReservePopulationsLive,
        comparison: ComparisonKind::ByteIdentical,
        notes: "stdout JSON compared byte-for-byte",
    },
    Workload {
        id: "redteam_corpus",
        tool: "redteam_corpus",
        description: "adversarial 12-category, 30-attack permanent refusal corpus",
        inputs: &[],
        output: OutputKind::Redteam,
        comparison: ComparisonKind::RedteamCanonical,
        notes: "decision records compared canonically; documented raw command-surface differences are not byte-identical (T11.132.2)",
    },
    Workload {
        id: "redteam_pipeline",
        tool: "redteam_pipeline",
        description: "adversarial 7-category, 109-attack pipeline refusal suite",
        inputs: &[],
        output: OutputKind::Redteam,
        comparison: ComparisonKind::RedteamCanonical,
        notes: "decision records compared canonically; documented raw command-surface differences are not byte-identical (T11.132.2)",
    },
];

impl Workload {
    fn artifacts(&self, out_dir: &Path) -> Vec<(String, PathBuf)> {
        match self.output {
            OutputKind::SealedReport => vec![
                ("json".to_string(), out_dir.join("out.json")),
                ("md".to_string(), out_dir.join("out.md")),
            ],
            OutputKind::SelfContainmentWrite => vec![
                ("json".to_string(), out_dir.join("status.json")),
                ("md".to_string(), out_dir.join("status.md")),
            ],
            OutputKind::SelectTargets | OutputKind::ClassifyStrata => {
                vec![("out".to_string(), out_dir.join("out.json"))]
            }
            OutputKind::ReservePopulationsLive | OutputKind::Redteam => Vec::new(),
        }
    }

    fn native_argv(&self, root: &Path, out_dir: &Path) -> Vec<String> {
        let mut args = Vec::new();
        match self.output {
            OutputKind::SealedReport => {
                let out_json = out_dir.join("out.json");
                let out_md = out_dir.join("out.md");
                args.extend([
                    "--root".to_string(),
                    ".".to_string(),
                    "--json-out".to_string(),
                    out_json.to_string_lossy().into_owned(),
                    "--md-out".to_string(),
                    out_md.to_string_lossy().into_owned(),
                ]);
            }
            OutputKind::SelfContainmentWrite => {
                let out_json = out_dir.join("status.json");
                let out_md = out_dir.join("status.md");
                args.extend([
                    "--root".to_string(),
                    ".".to_string(),
                    "--write".to_string(),
                    "--json".to_string(),
                    out_json.to_string_lossy().into_owned(),
                    "--md".to_string(),
                    out_md.to_string_lossy().into_owned(),
                ]);
            }
            OutputKind::SelectTargets | OutputKind::ClassifyStrata => {
                let out = out_dir.join("out.json");
                args.extend(["--out".to_string(), out.to_string_lossy().into_owned()]);
            }
            OutputKind::ReservePopulationsLive => {
                args.extend([
                    "--root".to_string(),
                    ".".to_string(),
                    "--rederive-v4-report".to_string(),
                    "-".to_string(),
                ]);
            }
            OutputKind::Redteam => args.push("--json".to_string()),
        }
        let _ = root;
        args
    }

    fn python_argv(&self, root: &Path, out_dir: &Path) -> Vec<String> {
        let mut argv = vec![format!("tools/{}.py", self.tool)];
        argv.extend(self.native_argv(root, out_dir));
        argv
    }
}

struct CapRun {
    rc: i32,
    elapsed_ms: f64,
    sampled_group_peak_rss_kb: u64,
    max_process_vmhwm_kb: u64,
    stdout: Vec<u8>,
    stderr: Vec<u8>,
    cap_summary: String,
}

fn parse_summary_field(line: &str, key: &str) -> Option<String> {
    let needle = format!("{key}=");
    let start = line.find(&needle)? + needle.len();
    let value: String = line[start..]
        .chars()
        .take_while(|c| !c.is_whitespace())
        .collect();
    if value.is_empty() {
        None
    } else {
        Some(value)
    }
}

fn parse_cap_summary(stderr: &str) -> Option<(i32, f64, u64, u64, String)> {
    for line in stderr.lines().rev() {
        if line.starts_with("cap.sh: group=") && line.contains("elapsed_s=") {
            let rc = parse_summary_field(line, "rc")?.parse::<i32>().ok()?;
            let elapsed = parse_summary_field(line, "elapsed_s")?
                .parse::<f64>()
                .ok()?;
            let sampled = parse_summary_field(line, "sampled_group_peak_rss_kb")?
                .parse::<u64>()
                .ok()?;
            let hwm = parse_summary_field(line, "max_process_vmhwm_kb")?
                .parse::<u64>()
                .ok()?;
            return Some((rc, elapsed, sampled, hwm, line.to_string()));
        }
    }
    None
}

fn child_stderr_from_cap(stderr: &str) -> Vec<u8> {
    let mut out = Vec::new();
    for line in stderr.lines() {
        if line.starts_with("cap.sh: preflight ")
            || line.starts_with("cap.sh: group=")
            || line.starts_with("cap.sh: TIMEOUT ")
        {
            continue;
        }
        out.extend_from_slice(line.as_bytes());
        out.push(b'\n');
    }
    out
}

fn run_capped(
    root: &Path,
    program: &str,
    args: &[String],
    impl_is_native: bool,
    cap: &str,
    timeout_s: u64,
) -> Result<CapRun, String> {
    let mut command = Command::new(root.join("tools/cap.sh"));
    command
        .arg("--timeout")
        .arg(timeout_s.to_string())
        .arg(cap)
        .arg("--")
        .arg(program)
        .args(args)
        .current_dir(root);
    if impl_is_native {
        command.env("TEKMERION_REPO_ROOT", root);
        command.env("TEKMERION_BIN_DIR", root.join("target/debug"));
    } else {
        command.env("PYTHONDONTWRITEBYTECODE", "1");
    }
    let output = command
        .output()
        .map_err(|err| format!("failed to launch cap.sh for {program}: {err}"))?;
    let stderr_text = String::from_utf8_lossy(&output.stderr).into_owned();
    let (rc, elapsed, sampled, hwm, summary) =
        parse_cap_summary(&stderr_text).ok_or_else(|| {
            format!(
                "missing cap.sh summary for {program}: rc={:?} stderr={stderr_text}",
                output.status.code()
            )
        })?;
    Ok(CapRun {
        rc,
        elapsed_ms: elapsed * 1000.0,
        sampled_group_peak_rss_kb: sampled,
        max_process_vmhwm_kb: hwm,
        stdout: output.stdout,
        stderr: child_stderr_from_cap(&stderr_text),
        cap_summary: summary,
    })
}

fn canonical_redteam(stdout: &[u8]) -> Option<String> {
    let doc = json::parse(stdout).ok()?;
    let attacks = doc.get("attacks")?.as_array()?;
    let mut rows = Vec::new();
    for attack in attacks {
        let mut members = BTreeMap::new();
        for field in DECISION_FIELDS {
            let value = attack.get(field)?;
            members.insert((*field).to_string(), value.clone());
        }
        rows.push(Json::Obj(members));
    }
    Some(json::encode(&Json::Arr(rows)))
}

struct ArtifactPair {
    label: String,
    python_exists: bool,
    native_exists: bool,
    python_bytes: Option<usize>,
    native_bytes: Option<usize>,
    python_sha256: Option<String>,
    native_sha256: Option<String>,
    equal: bool,
}

struct Equivalence {
    matched: bool,
    byte_identical: bool,
    rc_equal: bool,
    stdout_equal: bool,
    stderr_equal: bool,
    artifacts_equal: bool,
    canonical_decision_equal: Option<bool>,
    python_rc: i32,
    native_rc: i32,
    python_stdout_sha256: String,
    native_stdout_sha256: String,
    python_stderr_sha256: String,
    native_stderr_sha256: String,
    artifacts: Vec<ArtifactPair>,
    python_argv: Vec<String>,
    native_argv: Vec<String>,
}

fn save_raw(path: &Path, bytes: &[u8]) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|err| format!("{}: {err}", parent.display()))?;
    }
    fs::write(path, bytes).map_err(|err| format!("{}: {err}", path.display()))
}

fn read_artifact(path: &Path) -> Option<Vec<u8>> {
    if path.is_file() {
        fs::read(path).ok()
    } else {
        None
    }
}

fn remove_artifacts(artifacts: &[(String, PathBuf)]) {
    for (_, path) in artifacts {
        let _ = fs::remove_file(path);
    }
}

fn equivalence_check(
    root: &Path,
    raw_dir: &Path,
    work_dir: &Path,
    workload: &Workload,
    cap: &str,
    timeout_s: u64,
) -> Result<Equivalence, String> {
    let out_dir = work_dir.join("equivalence").join(workload.id);
    fs::create_dir_all(&out_dir).map_err(|err| format!("{}: {err}", out_dir.display()))?;
    let artifacts = workload.artifacts(&out_dir);
    remove_artifacts(&artifacts);
    let py_args = workload.python_argv(root, &out_dir);
    let py = run_capped(root, "python3", &py_args, false, cap, timeout_s)?;
    let py_artifacts: Vec<(String, Option<Vec<u8>>)> = artifacts
        .iter()
        .map(|(label, path)| (label.clone(), read_artifact(path)))
        .collect();
    let raw_base = raw_dir.join("equivalence").join(workload.id);
    save_raw(&raw_base.join("python.stdout"), &py.stdout)?;
    save_raw(&raw_base.join("python.stderr"), &py.stderr)?;
    for (label, data) in &py_artifacts {
        if let Some(bytes) = data {
            save_raw(&raw_base.join(format!("python.{label}")), bytes)?;
        }
    }
    remove_artifacts(&artifacts);

    let native_bin = root.join("target/debug").join(workload.tool);
    let native_args = workload.native_argv(root, &out_dir);
    let native = run_capped(
        root,
        &native_bin.to_string_lossy(),
        &native_args,
        true,
        cap,
        timeout_s,
    )?;
    let native_artifacts: Vec<(String, Option<Vec<u8>>)> = artifacts
        .iter()
        .map(|(label, path)| (label.clone(), read_artifact(path)))
        .collect();
    save_raw(&raw_base.join("native.stdout"), &native.stdout)?;
    save_raw(&raw_base.join("native.stderr"), &native.stderr)?;
    for (label, data) in &native_artifacts {
        if let Some(bytes) = data {
            save_raw(&raw_base.join(format!("native.{label}")), bytes)?;
        }
    }
    remove_artifacts(&artifacts);

    let mut artifact_pairs = Vec::new();
    let mut artifacts_equal = true;
    for (index, (label, _)) in artifacts.iter().enumerate() {
        let py_data = py_artifacts[index].1.as_ref();
        let native_data = native_artifacts[index].1.as_ref();
        let equal = py_data == native_data;
        artifacts_equal &= equal;
        artifact_pairs.push(ArtifactPair {
            label: label.clone(),
            python_exists: py_data.is_some(),
            native_exists: native_data.is_some(),
            python_bytes: py_data.map(|b| b.len()),
            native_bytes: native_data.map(|b| b.len()),
            python_sha256: py_data.map(|b| sha256::hex(b)),
            native_sha256: native_data.map(|b| sha256::hex(b)),
            equal,
        });
    }
    let rc_equal = py.rc == native.rc;
    let stdout_equal = py.stdout == native.stdout;
    let stderr_equal = py.stderr == native.stderr;
    let canonical = match workload.comparison {
        ComparisonKind::ByteIdentical => None,
        ComparisonKind::RedteamCanonical => {
            let py_canon = canonical_redteam(&py.stdout);
            let native_canon = canonical_redteam(&native.stdout);
            Some(py_canon.is_some() && py_canon == native_canon)
        }
    };
    let byte_identical = rc_equal && stdout_equal && stderr_equal && artifacts_equal;
    let matched = match workload.comparison {
        ComparisonKind::ByteIdentical => byte_identical,
        ComparisonKind::RedteamCanonical => rc_equal && stderr_equal && canonical == Some(true),
    };
    let mut py_argv_display = vec!["python3".to_string()];
    py_argv_display.extend(py_args);
    let mut native_argv_display = vec![native_bin.to_string_lossy().into_owned()];
    native_argv_display.extend(native_args);
    Ok(Equivalence {
        matched,
        byte_identical,
        rc_equal,
        stdout_equal,
        stderr_equal,
        artifacts_equal,
        canonical_decision_equal: canonical,
        python_rc: py.rc,
        native_rc: native.rc,
        python_stdout_sha256: sha256::hex(&py.stdout),
        native_stdout_sha256: sha256::hex(&native.stdout),
        python_stderr_sha256: sha256::hex(&py.stderr),
        native_stderr_sha256: sha256::hex(&native.stderr),
        artifacts: artifact_pairs,
        python_argv: py_argv_display,
        native_argv: native_argv_display,
    })
}

#[derive(Clone)]
struct TimingSample {
    rc: i32,
    elapsed_ms: f64,
    sampled_group_peak_rss_kb: u64,
    max_process_vmhwm_kb: u64,
    stdout_sha256: String,
    stdout_bytes: usize,
    stderr_sha256: String,
    stderr_bytes: usize,
    artifact_shas: Vec<String>,
    cap_summary: String,
}

fn run_iterations(
    root: &Path,
    raw_dir: &Path,
    work_dir: &Path,
    workload: &Workload,
    impl_name: &str,
    iterations: usize,
    cap: &str,
    timeout_s: u64,
    runs: &mut Vec<Json>,
) -> Result<Vec<TimingSample>, String> {
    let mut samples = Vec::new();
    let native = impl_name == "native";
    for iteration in 1..=iterations {
        let out_dir = work_dir
            .join("runs")
            .join(workload.id)
            .join(impl_name)
            .join(format!("iter_{iteration:02}"));
        fs::create_dir_all(&out_dir).map_err(|err| format!("{}: {err}", out_dir.display()))?;
        let artifacts = workload.artifacts(&out_dir);
        remove_artifacts(&artifacts);
        let args = workload.native_argv(root, &out_dir);
        let run = if native {
            let binary = root.join("target/debug").join(workload.tool);
            run_capped(root, &binary.to_string_lossy(), &args, true, cap, timeout_s)?
        } else {
            let mut py_args = vec![format!("tools/{}.py", workload.tool)];
            py_args.extend(args.clone());
            run_capped(root, "python3", &py_args, false, cap, timeout_s)?
        };
        let artifact_shas: Vec<String> = artifacts
            .iter()
            .map(|(label, path)| match read_artifact(path) {
                Some(bytes) => format!("{label}:{}:{}", bytes.len(), sha256::hex(&bytes)),
                None => format!("{label}:missing"),
            })
            .collect();
        remove_artifacts(&artifacts);
        let _ = fs::remove_dir_all(&out_dir);
        let sample = TimingSample {
            rc: run.rc,
            elapsed_ms: run.elapsed_ms,
            sampled_group_peak_rss_kb: run.sampled_group_peak_rss_kb,
            max_process_vmhwm_kb: run.max_process_vmhwm_kb,
            stdout_sha256: sha256::hex(&run.stdout),
            stdout_bytes: run.stdout.len(),
            stderr_sha256: sha256::hex(&run.stderr),
            stderr_bytes: run.stderr.len(),
            artifact_shas: artifact_shas.clone(),
            cap_summary: run.cap_summary.clone(),
        };
        runs.push(Json::object([
            ("workload", Json::Str(workload.id.to_string())),
            ("implementation", Json::Str(impl_name.to_string())),
            ("iteration", Json::UInt(iteration as u64)),
            ("rc", Json::Int(sample.rc as i64)),
            ("elapsed_ms", Json::Num(sample.elapsed_ms)),
            (
                "sampled_group_peak_rss_kb",
                Json::UInt(sample.sampled_group_peak_rss_kb),
            ),
            (
                "max_process_vmhwm_kb",
                Json::UInt(sample.max_process_vmhwm_kb),
            ),
            ("stdout_sha256", Json::Str(sample.stdout_sha256.clone())),
            ("stdout_bytes", Json::UInt(sample.stdout_bytes as u64)),
            ("stderr_sha256", Json::Str(sample.stderr_sha256.clone())),
            ("stderr_bytes", Json::UInt(sample.stderr_bytes as u64)),
            (
                "artifact_shas",
                Json::Arr(
                    sample
                        .artifact_shas
                        .iter()
                        .map(|s| Json::Str(s.clone()))
                        .collect(),
                ),
            ),
            ("cap_summary", Json::Str(sample.cap_summary.clone())),
        ]));
        samples.push(sample);
        let _ = raw_dir;
    }
    Ok(samples)
}

fn stats_json(values: &[f64]) -> Json {
    if values.is_empty() {
        return Json::object([
            ("n", Json::UInt(0)),
            ("median_ms", Json::Null),
            ("mean_ms", Json::Null),
            ("min_ms", Json::Null),
            ("max_ms", Json::Null),
        ]);
    }
    let mut sorted = values.to_vec();
    sorted.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let n = sorted.len() as f64;
    let mean = sorted.iter().sum::<f64>() / n;
    let median = if sorted.len() % 2 == 1 {
        sorted[sorted.len() / 2]
    } else {
        (sorted[sorted.len() / 2 - 1] + sorted[sorted.len() / 2]) / 2.0
    };
    Json::object([
        ("n", Json::UInt(values.len() as u64)),
        ("median_ms", Json::Num(median)),
        ("mean_ms", Json::Num(mean)),
        ("min_ms", Json::Num(sorted[0])),
        ("max_ms", Json::Num(sorted[sorted.len() - 1])),
    ])
}

fn summary_for(samples: &[TimingSample]) -> Json {
    let all: Vec<f64> = samples.iter().map(|s| s.elapsed_ms).collect();
    let warm: Vec<f64> = samples.iter().skip(1).map(|s| s.elapsed_ms).collect();
    let cold_ms = samples.first().map(|s| s.elapsed_ms).unwrap_or(0.0);
    let peak_hwm = samples
        .iter()
        .map(|s| s.max_process_vmhwm_kb)
        .max()
        .unwrap_or(0);
    let peak_sampled = samples
        .iter()
        .map(|s| s.sampled_group_peak_rss_kb)
        .max()
        .unwrap_or(0);
    let peak_rss = peak_hwm.max(peak_sampled);
    Json::object([
        ("iterations", Json::UInt(samples.len() as u64)),
        ("cold_ms", Json::Num(cold_ms)),
        ("warm", stats_json(&warm)),
        ("all", stats_json(&all)),
        ("peak_rss_kb_max", Json::UInt(peak_rss)),
        ("peak_vmhwm_kb_max", Json::UInt(peak_hwm)),
        ("peak_sampled_group_rss_kb_max", Json::UInt(peak_sampled)),
        ("all_rc_zero", Json::Bool(samples.iter().all(|s| s.rc == 0))),
    ])
}

fn command_output(root: &Path, program: &str, args: &[&str]) -> String {
    Command::new(program)
        .args(args)
        .current_dir(root)
        .output()
        .map(|out| {
            let mut merged = String::from_utf8_lossy(&out.stdout).into_owned();
            let stderr = String::from_utf8_lossy(&out.stderr);
            if !stderr.is_empty() {
                if !merged.is_empty() && !merged.ends_with('\n') {
                    merged.push('\n');
                }
                merged.push_str(&stderr);
            }
            merged.trim_end().to_string()
        })
        .unwrap_or_else(|err| format!("unavailable: {err}"))
}

fn write_text(path: &Path, text: &str) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|err| format!("{}: {err}", parent.display()))?;
    }
    fs::write(path, text.as_bytes()).map_err(|err| format!("{}: {err}", path.display()))
}

fn render_md(doc: &Json) -> String {
    let mut out = String::new();
    out.push_str("# T11.132.7 consolidated-system benchmark vs Python prototypes\n\n");
    out.push_str("Generated by `consolidated_bench`; every measured command ran sequentially through `tools/cap.sh`. ");
    out.push_str("`elapsed_ms` is the cap.sh wall time from wrapper start to child completion (wrapper-inclusive and identical for both implementations). ");
    out.push_str("The first iteration is reported as `cold`; warm statistics exclude it. Raw per-iteration records, equivalence outputs and exact commands are under `research/receipts/t11_132_7-measurements/`.\n\n");
    if let Some(host) = doc.get("host") {
        out.push_str("## Host context\n\n");
        for key in [
            "uname",
            "nproc",
            "free_g",
            "rustc",
            "cargo",
            "python",
            "llvm_objdump",
            "git",
        ] {
            if let Some(value) = host.get(key).and_then(Json::as_str) {
                out.push_str(&format!("- `{key}`: `{}`\n", value.replace('\n', " | ")));
            }
        }
        out.push('\n');
    }
    if let Some(method) = doc.get("methodology").and_then(Json::as_obj) {
        out.push_str("## Methodology\n\n");
        for (key, value) in method {
            if let Some(text) = value.as_str() {
                out.push_str(&format!("- `{key}`: {text}\n"));
            }
        }
        out.push('\n');
    }
    if let Some(workloads) = doc.get("workloads").and_then(Json::as_array) {
        out.push_str("## Results\n\n");
        out.push_str("| workload | equivalence | Python warm median ms | Native warm median ms | Python cold ms | Native cold ms | Native/Python median | Python peak RSS kB | Native peak RSS kB |\n");
        out.push_str("|---|---|---:|---:|---:|---:|---:|---:|---:|\n");
        for workload in workloads {
            let id = workload.get("id").and_then(Json::as_str).unwrap_or("");
            let equiv = workload.get("equivalence");
            let matched = equiv
                .and_then(|e| e.get("matched"))
                .and_then(Json::as_bool)
                .unwrap_or(false);
            let byte_identical = equiv
                .and_then(|e| e.get("byte_identical"))
                .and_then(Json::as_bool)
                .unwrap_or(false);
            let eq_label = if matched && byte_identical {
                "matched/byte-identical"
            } else if matched {
                "matched/canonical"
            } else {
                "NOT matched"
            };
            let summary = workload.get("summary");
            let side = |name: &str| summary.and_then(|s| s.get(name));
            let num = |value: Option<&Json>, key: &str| -> Option<f64> {
                value.and_then(|v| v.get(key)).and_then(Json::as_f64)
            };
            let py_warm = side("python")
                .and_then(|s| s.get("warm"))
                .and_then(|w| w.get("median_ms"))
                .and_then(Json::as_f64)
                .unwrap_or(0.0);
            let native_warm = side("native")
                .and_then(|s| s.get("warm"))
                .and_then(|w| w.get("median_ms"))
                .and_then(Json::as_f64)
                .unwrap_or(0.0);
            let py_cold = num(side("python"), "cold_ms").unwrap_or(0.0);
            let native_cold = num(side("native"), "cold_ms").unwrap_or(0.0);
            let ratio = if native_warm > 0.0 {
                py_warm / native_warm
            } else {
                0.0
            };
            let peak = |name: &str| {
                side(name)
                    .and_then(|s| s.get("peak_rss_kb_max"))
                    .and_then(Json::as_u64)
                    .unwrap_or(0)
            };
            out.push_str(&format!(
                "| `{id}` | {eq_label} | {py_warm:.3} | {native_warm:.3} | {py_cold:.3} | {native_cold:.3} | {ratio:.3}x | {} | {} |\n",
                peak("python"),
                peak("native")
            ));
        }
        out.push('\n');
        out.push_str("## Per-workload detail\n\n");
        for workload in workloads {
            let id = workload.get("id").and_then(Json::as_str).unwrap_or("");
            out.push_str(&format!("### `{id}`\n\n"));
            if let Some(desc) = workload.get("description").and_then(Json::as_str) {
                out.push_str(&format!("{desc}\n\n"));
            }
            if let Some(equiv) = workload.get("equivalence") {
                out.push_str(&format!(
                    "- matched={}, byte_identical={}, rc_equal={}, stdout_equal={}, stderr_equal={}, artifacts_equal={}, canonical_decision_equal={}\n",
                    equiv.get("matched").and_then(Json::as_bool).unwrap_or(false),
                    equiv.get("byte_identical").and_then(Json::as_bool).unwrap_or(false),
                    equiv.get("rc_equal").and_then(Json::as_bool).unwrap_or(false),
                    equiv.get("stdout_equal").and_then(Json::as_bool).unwrap_or(false),
                    equiv.get("stderr_equal").and_then(Json::as_bool).unwrap_or(false),
                    equiv.get("artifacts_equal").and_then(Json::as_bool).unwrap_or(false),
                    equiv
                        .get("canonical_decision_equal")
                        .and_then(Json::as_bool)
                        .map(|b| b.to_string())
                        .unwrap_or_else(|| "n/a".to_string())
                ));
            }
            if let Some(notes) = workload.get("notes").and_then(Json::as_str) {
                out.push_str(&format!("- notes: {notes}\n"));
            }
            for side_name in ["python", "native"] {
                if let Some(side) = workload.get("summary").and_then(|s| s.get(side_name)) {
                    out.push_str(&format!("- {side_name}: "));
                    if let Some(warm) = side.get("warm") {
                        out.push_str(&format!(
                            "warm median={:.3} ms mean={:.3} min={:.3} max={:.3} (n={}); ",
                            warm.get("median_ms").and_then(Json::as_f64).unwrap_or(0.0),
                            warm.get("mean_ms").and_then(Json::as_f64).unwrap_or(0.0),
                            warm.get("min_ms").and_then(Json::as_f64).unwrap_or(0.0),
                            warm.get("max_ms").and_then(Json::as_f64).unwrap_or(0.0),
                            warm.get("n").and_then(Json::as_u64).unwrap_or(0)
                        ));
                    }
                    out.push_str(&format!(
                        "cold={:.3} ms; peak_rss_kb_max={}\n",
                        side.get("cold_ms").and_then(Json::as_f64).unwrap_or(0.0),
                        side.get("peak_rss_kb_max")
                            .and_then(Json::as_u64)
                            .unwrap_or(0)
                    ));
                }
            }
            out.push('\n');
        }
    }
    if let Some(excluded) = doc.get("excluded").and_then(Json::as_array) {
        out.push_str("## Excluded workloads\n\n");
        for item in excluded {
            out.push_str(&format!(
                "- `{}`: {}\n",
                item.get("id").and_then(Json::as_str).unwrap_or(""),
                item.get("reason").and_then(Json::as_str).unwrap_or("")
            ));
        }
        out.push('\n');
    }
    if let Some(limits) = doc.get("limits").and_then(Json::as_array) {
        out.push_str("## Honest limits\n\n");
        for item in limits {
            if let Some(text) = item.as_str() {
                out.push_str(&format!("- {text}\n"));
            }
        }
        out.push('\n');
    }
    out
}

pub struct BenchOptions {
    pub root: PathBuf,
    pub iterations: usize,
    pub out_json: PathBuf,
    pub out_md: PathBuf,
    pub raw_dir: PathBuf,
    pub cap: String,
    pub timeout_s: u64,
}

pub fn run_benchmark(options: &BenchOptions) -> Result<Json, String> {
    let root = &options.root;
    if !root.join("tools/cap.sh").is_file() {
        return Err(format!(
            "{} is not the repository root (tools/cap.sh missing)",
            root.display()
        ));
    }
    let raw_dir = &options.raw_dir;
    if raw_dir.exists() {
        fs::remove_dir_all(raw_dir).map_err(|err| format!("{}: {err}", raw_dir.display()))?;
    }
    fs::create_dir_all(raw_dir).map_err(|err| format!("{}: {err}", raw_dir.display()))?;
    let work_dir = std::env::temp_dir().join(format!(
        "tekmerion-t11-132-7-bench-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0)
    ));
    if work_dir.exists() {
        fs::remove_dir_all(&work_dir).map_err(|err| format!("{}: {err}", work_dir.display()))?;
    }
    fs::create_dir_all(&work_dir).map_err(|err| format!("{}: {err}", work_dir.display()))?;

    let host = Json::object([
        ("uname", Json::Str(command_output(root, "uname", &["-a"]))),
        ("nproc", Json::Str(command_output(root, "nproc", &[]))),
        ("free_g", Json::Str(command_output(root, "free", &["-g"]))),
        (
            "rustc",
            Json::Str(command_output(root, "rustc", &["--version"])),
        ),
        (
            "cargo",
            Json::Str(command_output(root, "cargo", &["--version"])),
        ),
        (
            "python",
            Json::Str(command_output(root, "python3", &["--version"])),
        ),
        (
            "llvm_objdump",
            Json::Str(command_output(root, "llvm-objdump", &["--version"])),
        ),
        (
            "git",
            Json::Str(command_output(root, "git", &["--version"])),
        ),
        (
            "target_debug_native_built",
            Json::Bool(
                WORKLOADS
                    .iter()
                    .all(|w| root.join("target/debug").join(w.tool).is_file()),
            ),
        ),
        (
            "python_runtime_gate_summary",
            Json::Str(python_runtime_gate::check(root).summary()),
        ),
    ]);
    write_text(&raw_dir.join("host.txt"), &json::encode_pretty(&host, 2))?;
    write_text(
        &raw_dir.join("free_g.txt"),
        &command_output(root, "free", &["-g"]),
    )?;

    let mut runs: Vec<Json> = Vec::new();
    let mut workload_docs = Vec::new();
    let mut commands_text = String::new();

    for workload in WORKLOADS {
        let equivalence = equivalence_check(
            root,
            raw_dir,
            &work_dir,
            workload,
            &options.cap,
            options.timeout_s,
        )?;
        commands_text.push_str(&format!("## {}\n", workload.id));
        commands_text.push_str(&format!("python: {}\n", equivalence.python_argv.join(" ")));
        commands_text.push_str(&format!("native: {}\n", equivalence.native_argv.join(" ")));
        let python_samples = run_iterations(
            root,
            raw_dir,
            &work_dir,
            workload,
            "python",
            options.iterations,
            &options.cap,
            options.timeout_s,
            &mut runs,
        )?;
        let native_samples = run_iterations(
            root,
            raw_dir,
            &work_dir,
            workload,
            "native",
            options.iterations,
            &options.cap,
            options.timeout_s,
            &mut runs,
        )?;
        let py_summary = summary_for(&python_samples);
        let native_summary = summary_for(&native_samples);
        let py_median = py_summary
            .get("warm")
            .and_then(|w| w.get("median_ms"))
            .and_then(Json::as_f64)
            .unwrap_or(0.0);
        let native_median = native_summary
            .get("warm")
            .and_then(|w| w.get("median_ms"))
            .and_then(Json::as_f64)
            .unwrap_or(0.0);
        let ratio = if native_median > 0.0 {
            py_median / native_median
        } else {
            0.0
        };
        let regression = native_median > py_median;
        let artifact_json: Vec<Json> = equivalence
            .artifacts
            .iter()
            .map(|a| {
                Json::object([
                    ("label", Json::Str(a.label.clone())),
                    ("python_exists", Json::Bool(a.python_exists)),
                    ("native_exists", Json::Bool(a.native_exists)),
                    (
                        "python_bytes",
                        a.python_bytes
                            .map(|b| Json::UInt(b as u64))
                            .unwrap_or(Json::Null),
                    ),
                    (
                        "native_bytes",
                        a.native_bytes
                            .map(|b| Json::UInt(b as u64))
                            .unwrap_or(Json::Null),
                    ),
                    (
                        "python_sha256",
                        a.python_sha256.clone().map(Json::Str).unwrap_or(Json::Null),
                    ),
                    (
                        "native_sha256",
                        a.native_sha256.clone().map(Json::Str).unwrap_or(Json::Null),
                    ),
                    ("equal", Json::Bool(a.equal)),
                ])
            })
            .collect();
        let equivalence_json = Json::object([
            ("matched", Json::Bool(equivalence.matched)),
            ("byte_identical", Json::Bool(equivalence.byte_identical)),
            ("rc_equal", Json::Bool(equivalence.rc_equal)),
            ("stdout_equal", Json::Bool(equivalence.stdout_equal)),
            ("stderr_equal", Json::Bool(equivalence.stderr_equal)),
            ("artifacts_equal", Json::Bool(equivalence.artifacts_equal)),
            (
                "canonical_decision_equal",
                equivalence
                    .canonical_decision_equal
                    .map(Json::Bool)
                    .unwrap_or(Json::Null),
            ),
            ("python_rc", Json::Int(equivalence.python_rc as i64)),
            ("native_rc", Json::Int(equivalence.native_rc as i64)),
            (
                "python_stdout_sha256",
                Json::Str(equivalence.python_stdout_sha256.clone()),
            ),
            (
                "native_stdout_sha256",
                Json::Str(equivalence.native_stdout_sha256.clone()),
            ),
            (
                "python_stderr_sha256",
                Json::Str(equivalence.python_stderr_sha256.clone()),
            ),
            (
                "native_stderr_sha256",
                Json::Str(equivalence.native_stderr_sha256.clone()),
            ),
            ("artifacts", Json::Arr(artifact_json)),
            (
                "python_argv",
                Json::Arr(
                    equivalence
                        .python_argv
                        .iter()
                        .map(|s| Json::Str(s.clone()))
                        .collect(),
                ),
            ),
            (
                "native_argv",
                Json::Arr(
                    equivalence
                        .native_argv
                        .iter()
                        .map(|s| Json::Str(s.clone()))
                        .collect(),
                ),
            ),
        ]);
        workload_docs.push(Json::object([
            ("id", Json::Str(workload.id.to_string())),
            ("description", Json::Str(workload.description.to_string())),
            ("tool", Json::Str(workload.tool.to_string())),
            (
                "python_prototype",
                Json::Str(format!("tools/{}.py", workload.tool)),
            ),
            (
                "native",
                Json::object([
                    ("binary", Json::Str(format!("src/bin/{}.rs", workload.tool))),
                    (
                        "module",
                        Json::Str(format!("src/tools/{}.rs", workload.tool)),
                    ),
                    (
                        "owner",
                        Json::Str(format!("src/tools/{}.rs", workload.tool)),
                    ),
                ]),
            ),
            (
                "inputs",
                Json::Arr(
                    workload
                        .inputs
                        .iter()
                        .map(|p| Json::Str((*p).to_string()))
                        .collect(),
                ),
            ),
            ("notes", Json::Str(workload.notes.to_string())),
            ("equivalence", equivalence_json),
            (
                "summary",
                Json::object([
                    ("python", py_summary),
                    ("native", native_summary),
                    ("python_over_native_warm_median", Json::Num(ratio)),
                    (
                        "native_slower_than_python_warm_median",
                        Json::Bool(regression),
                    ),
                ]),
            ),
            (
                "raw_equivalence_dir",
                Json::Str(format!(
                    "{}/equivalence/{}",
                    options.raw_dir.to_string_lossy(),
                    workload.id
                )),
            ),
        ]));
    }

    write_text(&raw_dir.join("commands.txt"), &commands_text)?;
    let runs_text = runs.iter().map(json::encode).collect::<Vec<_>>().join("\n") + "\n";
    write_text(&raw_dir.join("runs.jsonl"), &runs_text)?;

    let excluded = Json::array(vec![Json::object([
        ("id", Json::Str("native_certificate_verify".to_string())),
        (
            "reason",
            Json::Str(
                "No prior Python certificate-verification CLI exists in the repository or the frozen oracle manifest; the native `tekmerion verify` path is a new Rust consolidation and has no matched Python baseline." .to_string(),
            ),
        ),
    ])]);

    let limits = Json::array(vec![
        Json::Str("Measurements are wall-clock times from `tools/cap.sh` (wrapper-inclusive, identical methodology for both implementations); host load and page-cache state are not controlled beyond sequential runs.".to_string()),
        Json::Str("The first iteration is reported as `cold`; warm statistics exclude it. Nine iterations were used; small workloads are sensitive to wrapper overhead and scheduler noise.".to_string()),
        Json::Str("Peak RSS comes from `tools/cap.sh`: `max_process_vmhwm_kb` is exact for observed processes, while the 0.5 s group sampler can miss short peaks. A value of 0 means the sampler missed the short-lived process; it is reported honestly, not replaced with a fabricated number.".to_string()),
        Json::Str("Red-team workloads compare canonical decision records; raw stdout is not byte-identical because of documented command-surface and two excerpt differences from T11.132.2. All byte-identical workloads compare exit code, stdout, stderr and generated artifacts.".to_string()),
        Json::Str("No kernel, HOL Light proof, cargo proof, live compiler, network access or sealed capture was run; classify_sealed_targets reads committed object files and invokes llvm-objdump.".to_string()),
        Json::Str("Native binaries were measured from the unoptimized target/debug dev profile (opt-level 0). Two bounded --release builds (opt-level 3 and opt-level 1) exceeded the 8G build cap on this host, so no optimized native timing is claimed; the debug build is a conservative measurement, not a production-release performance claim.".to_string()),
        Json::Str("This is measurement of representative recorded workloads, not a universal superiority claim.".to_string()),
    ]);

    let mut doc_members = vec![
        ("schema", Json::Str(SCHEMA.to_string())),
        ("task", Json::Str(TASK.to_string())),
        (
            "title",
            Json::Str(
                "Consolidated Rust system benchmark against previous Python prototypes"
                    .to_string(),
            ),
        ),
        (
            "methodology",
            Json::object([
                (
                    "timing",
                    Json::Str("tools/cap.sh elapsed_s from wrapper start to child completion, reported in ms".to_string()),
                ),
                (
                    "iterations",
                    Json::UInt(options.iterations as u64),
                ),
                ("cold_definition", Json::Str("iteration 1; warm statistics exclude iteration 1".to_string())),
                ("cap", Json::Str(options.cap.clone())),
                ("per_process_timeout_s", Json::UInt(options.timeout_s)),
                ("native_build", Json::Str("target/debug dev profile (opt-level 0): the --release opt-level 3 and opt-level 1 builds both failed under the 8G cap on this host; recorded in the receipt".to_string())),
                ("parallelism", Json::Str("sequential (one process at a time)".to_string())),
                ("output_equivalence", Json::Str("byte-identical rc/stdout/stderr/artifacts for the five deterministic gates; canonical decision record equality for the two red-team suites with raw stdout differences recorded".to_string())),
                ("setup_complexity", Json::Str("Python requires a python3 interpreter/runtime plus stdlib; native binaries are standalone Rust executables with no Python runtime requirement (external git/llvm-objdump dependencies are recorded per workload)".to_string())),
                ("raw_dir", Json::Str(options.raw_dir.to_string_lossy().into_owned())),
            ]),
        ),
        ("host", host),
        ("workloads", Json::Arr(workload_docs)),
        ("excluded", excluded),
        ("limits", limits),
    ];
    doc_members.push((
        "setup_complexity",
        Json::object([
            (
                "python",
                Json::Str("python3 interpreter (3.x) is required to run the prototype; script imports repository tools modules".to_string()),
            ),
            (
                "native",
                Json::Str("compiled Rust binary from cargo build --offline; no Python runtime, no interpreter startup".to_string()),
            ),
            (
                "external_verification_dependencies",
                Json::Str("git for repository/identity checks where applicable; llvm-objdump for classify_sealed_targets; tools/cap.sh itself is POSIX shell".to_string()),
            ),
        ]),
    ));
    let doc = Json::Obj(
        doc_members
            .into_iter()
            .map(|(k, v)| (k.to_string(), v))
            .collect(),
    );

    // Validate the report against the committed schema before writing it.
    let schema_path = root.join(SCHEMA_PATH);
    if schema_path.is_file() {
        if let Err(errors) = schema_validate::validate_file(&schema_path, &doc) {
            return Err(format!(
                "benchmark report failed schema validation: {}",
                errors.join("; ")
            ));
        }
    }

    let json_text = format!("{}\n", json::encode_pretty(&doc, 2));
    let md_text = render_md(&doc);
    write_text(&options.out_json, &json_text)?;
    write_text(&options.out_md, &md_text)?;
    let _ = fs::remove_dir_all(&work_dir);
    Ok(doc)
}

const USAGE: &str = "usage: consolidated_bench [--root DIR] [--iterations N] [--out-json PATH] [--out-md PATH] [--raw-dir DIR] [--cap MEM] [--timeout SECS]";

pub fn run_cli(args: &[String]) -> i32 {
    let mut root = PathBuf::from(".");
    let mut iterations = 9usize;
    let mut out_json = PathBuf::from(DEFAULT_REPORT_JSON);
    let mut out_md = PathBuf::from(DEFAULT_REPORT_MD);
    let mut raw_dir = PathBuf::from(DEFAULT_RAW_DIR);
    let mut cap = "4G".to_string();
    let mut timeout_s = 120u64;
    let mut i = 0usize;
    while i < args.len() {
        match args[i].as_str() {
            "--root" => {
                i += 1;
                if i >= args.len() {
                    eprintln!("consolidated_bench: --root needs a directory");
                    return 2;
                }
                root = PathBuf::from(&args[i]);
            }
            "--iterations" => {
                i += 1;
                if i >= args.len() {
                    eprintln!("consolidated_bench: --iterations needs a number");
                    return 2;
                }
                match args[i].parse::<usize>() {
                    Ok(n) if n >= 2 => iterations = n,
                    _ => {
                        eprintln!("consolidated_bench: --iterations must be >= 2");
                        return 2;
                    }
                }
            }
            "--out-json" => {
                i += 1;
                if i >= args.len() {
                    eprintln!("consolidated_bench: --out-json needs a path");
                    return 2;
                }
                out_json = PathBuf::from(&args[i]);
            }
            "--out-md" => {
                i += 1;
                if i >= args.len() {
                    eprintln!("consolidated_bench: --out-md needs a path");
                    return 2;
                }
                out_md = PathBuf::from(&args[i]);
            }
            "--raw-dir" => {
                i += 1;
                if i >= args.len() {
                    eprintln!("consolidated_bench: --raw-dir needs a path");
                    return 2;
                }
                raw_dir = PathBuf::from(&args[i]);
            }
            "--cap" => {
                i += 1;
                if i >= args.len() {
                    eprintln!("consolidated_bench: --cap needs a value");
                    return 2;
                }
                cap = args[i].clone();
            }
            "--timeout" => {
                i += 1;
                if i >= args.len() {
                    eprintln!("consolidated_bench: --timeout needs seconds");
                    return 2;
                }
                match args[i].parse::<u64>() {
                    Ok(n) if n > 0 => timeout_s = n,
                    _ => {
                        eprintln!("consolidated_bench: --timeout must be > 0");
                        return 2;
                    }
                }
            }
            "-h" | "--help" => {
                println!("{USAGE}");
                return 0;
            }
            other => {
                eprintln!("consolidated_bench: unknown argument {other}");
                eprintln!("{USAGE}");
                return 2;
            }
        }
        i += 1;
    }
    if !root.is_dir() {
        eprintln!(
            "consolidated_bench: root is not a directory: {}",
            root.display()
        );
        return 1;
    }
    let out_json_abs = if out_json.is_absolute() {
        out_json
    } else {
        root.join(out_json)
    };
    let out_md_abs = if out_md.is_absolute() {
        out_md
    } else {
        root.join(out_md)
    };
    let raw_abs = if raw_dir.is_absolute() {
        raw_dir
    } else {
        root.join(raw_dir)
    };
    let options = BenchOptions {
        root: root.clone(),
        iterations,
        out_json: out_json_abs,
        out_md: out_md_abs,
        raw_dir: raw_abs,
        cap,
        timeout_s,
    };
    match run_benchmark(&options) {
        Ok(doc) => {
            let count = doc
                .get("workloads")
                .and_then(Json::as_array)
                .map(|a| a.len())
                .unwrap_or(0);
            println!(
                "CONSOLIDATED_BENCH_OK workloads={} iterations={} json={} md={} raw_dir={}",
                count,
                iterations,
                options.out_json.display(),
                options.out_md.display(),
                options.raw_dir.display()
            );
            0
        }
        Err(err) => {
            eprintln!("CONSOLIDATED_BENCH_ERROR {err}");
            1
        }
    }
}
