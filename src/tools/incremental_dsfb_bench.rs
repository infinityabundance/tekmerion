//! Native port of `tools/incremental_dsfb_bench.py` (T11.131.7b).
//!
//! Compiles `tools/incremental_dsfb.rs` and `tools/native_arith_check.rs` with
//! `rustc` into a temporary directory and records the committed fixture
//! benchmark report. The harness is bounded (temporary directory, wall-clock
//! timeouts) and can be driven with a stub `rustc` on `PATH` for deterministic
//! structural parity tests. **Not on the verdict path.**

use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::atomic::{AtomicU64, Ordering};

use crate::tools::measurement_util::PValue;
use crate::tools::ordered_json::{self, OJson};
use crate::tools::sha256;
use crate::tools::subprocess::{self, SubprocessOptions};

const SYSTEMS: &[(&str, &str, &str)] = &[
    (
        "research/fixtures/incremental-dsfb/fold4_missing_terminal.system",
        "research/fixtures/incremental-dsfb/fold4_missing_terminal.candidates",
        "derived from committed fold4.system dropping f10; decoy + dependent candidates",
    ),
    (
        "research/fixtures/incremental-dsfb/montmul_n4_missing_net_top.system",
        "research/fixtures/incremental-dsfb/montmul_n4_missing_net_top.candidates",
        "derived from committed montmul_n4.system dropping f116..f123; one dropped relation stays irrelevant",
    ),
    (
        "research/fixtures/incremental-dsfb/montmul_n4_missing_net_top12.system",
        "research/fixtures/incremental-dsfb/montmul_n4_missing_net_top12.candidates",
        "derived from committed montmul_n4.system dropping f112..f123; 12-step addition sequence",
    ),
];

static TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);

fn repo_root() -> PathBuf {
    std::env::var_os("TEKMERION_REPO_ROOT")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")))
}

fn sha256_file(path: &Path) -> Result<String, String> {
    sha256::hex_file(path)
}

fn run(
    command: &[String],
    cwd: &Path,
    timeout_s: u64,
) -> Result<subprocess::SubprocessOutput, String> {
    let options = SubprocessOptions {
        cwd: Some(cwd.to_path_buf()),
        timeout_ms: Some(timeout_s * 1000),
        ..SubprocessOptions::default()
    };
    subprocess::run(command, &options).map_err(|error| error.message)
}

fn ojson_to_pvalue(value: OJson) -> PValue {
    match value {
        OJson::Null => PValue::Null,
        OJson::Bool(flag) => PValue::Bool(flag),
        OJson::Int(number) => PValue::Int(number),
        OJson::UInt(number) => PValue::UInt(number),
        OJson::Float(number) => PValue::Float(number),
        OJson::Str(text) => PValue::Str(text),
        OJson::Arr(items) => PValue::Arr(items.into_iter().map(ojson_to_pvalue).collect()),
        OJson::Obj(members) => PValue::Obj(
            members
                .into_iter()
                .map(|(key, value)| (key, ojson_to_pvalue(value)))
                .collect(),
        ),
    }
}

fn parse_json(text: &str) -> Result<PValue, String> {
    ordered_json::parse(text.as_bytes()).map(ojson_to_pvalue)
}

fn parse_peak_rss(stderr: &str) -> Option<i64> {
    let needle = "peak_rss_kb=";
    let pos = stderr.find(needle)?;
    let rest = &stderr[pos + needle.len()..];
    let digits: String = rest.chars().take_while(|ch| ch.is_ascii_digit()).collect();
    if digits.is_empty() {
        None
    } else {
        digits.parse::<i64>().ok()
    }
}

fn find_in_path(program: &str) -> Option<PathBuf> {
    if program.contains('/') {
        let path = PathBuf::from(program);
        return if path.is_file() { Some(path) } else { None };
    }
    let path_var = std::env::var_os("PATH")?;
    for dir in std::env::split_paths(&path_var) {
        let candidate = dir.join(program);
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    None
}

fn temp_dir(prefix: &str) -> Result<PathBuf, String> {
    let counter = TEMP_COUNTER.fetch_add(1, Ordering::SeqCst);
    let base = std::env::temp_dir().join(format!("{prefix}{}-{counter}", std::process::id()));
    let _ = fs::remove_dir_all(&base);
    fs::create_dir_all(&base)
        .map_err(|error| format!("cannot create {}: {error}", base.display()))?;
    Ok(base)
}

fn bench_one(
    root: &Path,
    tool_bin: &Path,
    native_bin: &Path,
    system_rel: &str,
    candidates_rel: &str,
    provenance: &str,
    iterations: i64,
    warmup: i64,
) -> Result<PValue, String> {
    let system_path = root.join(system_rel);
    let candidates_path = root.join(candidates_rel);
    if !system_path.is_file() {
        return Err(format!("missing committed fixture {system_rel}"));
    }
    if !candidates_path.is_file() {
        return Err(format!("missing committed candidates {candidates_rel}"));
    }
    let cert_path = std::env::temp_dir().join(format!(
        "tekmerion-incremental-dsfb-{}-{}.cert",
        std::process::id(),
        TEMP_COUNTER.fetch_add(1, Ordering::SeqCst)
    ));
    let _ = fs::remove_file(&cert_path);

    let result = (|| -> Result<PValue, String> {
        let run_output = run(
            &[
                tool_bin.to_string_lossy().into_owned(),
                "run".into(),
                system_path.to_string_lossy().into_owned(),
                "--candidates".into(),
                candidates_path.to_string_lossy().into_owned(),
                "--schedule".into(),
                "cost".into(),
                "--out".into(),
                cert_path.to_string_lossy().into_owned(),
                "--json".into(),
            ],
            root,
            600,
        )?;
        if run_output.exit_code != Some(0) {
            return Err(format!(
                "run failed for {system_rel}: rc={}\n{}\n{}",
                run_output.exit_code.unwrap_or(-1),
                run_output.stdout_lossy(),
                run_output.stderr_lossy()
            ));
        }
        let run_json = parse_json(&run_output.stdout_lossy())?;
        let cert_sha = sha256_file(&cert_path)?;
        let native_check = {
            let native = run(
                &[
                    native_bin.to_string_lossy().into_owned(),
                    "verify".into(),
                    cert_path.to_string_lossy().into_owned(),
                ],
                root,
                120,
            )?;
            PValue::Obj(vec![
                (
                    "returncode".into(),
                    PValue::Int(native.exit_code.map(i64::from).unwrap_or(-1)),
                ),
                ("stdout".into(), PValue::str(native.stdout_lossy().trim())),
                ("stderr".into(), PValue::str(native.stderr_lossy().trim())),
            ])
        };
        let bench_output = run(
            &[
                tool_bin.to_string_lossy().into_owned(),
                "bench".into(),
                system_path.to_string_lossy().into_owned(),
                "--candidates".into(),
                candidates_path.to_string_lossy().into_owned(),
                "--schedule".into(),
                "cost".into(),
                "--iterations".into(),
                iterations.to_string(),
                "--warmup".into(),
                warmup.to_string(),
                "--json".into(),
            ],
            root,
            600,
        )?;
        if bench_output.exit_code != Some(0) {
            return Err(format!(
                "bench failed for {system_rel}: rc={}\n{}\n{}",
                bench_output.exit_code.unwrap_or(-1),
                bench_output.stdout_lossy(),
                bench_output.stderr_lossy()
            ));
        }
        let bench_json = parse_json(&bench_output.stdout_lossy())?;

        let get = |value: &PValue, path: &[&str]| -> PValue {
            let mut current = value;
            for key in path {
                match current.get(key) {
                    Some(next) => current = next,
                    None => return PValue::Null,
                }
            }
            current.clone()
        };
        let certificate = PValue::Obj(vec![
            ("digest".into(), get(&run_json, &["certificate", "digest"])),
            ("sha256_file".into(), PValue::str(cert_sha)),
            ("scale".into(), get(&run_json, &["certificate", "scale"])),
            (
                "nonzero_coeffs".into(),
                get(&run_json, &["certificate", "nonzero_coeffs"]),
            ),
            (
                "fact_count".into(),
                get(&run_json, &["certificate", "fact_count"]),
            ),
            (
                "payload_bytes".into(),
                get(&run_json, &["certificate", "payload_bytes"]),
            ),
            (
                "residual_rows".into(),
                get(&run_json, &["certificate", "residual_rows"]),
            ),
            (
                "forms_terms_checked".into(),
                get(&run_json, &["certificate", "forms_terms_checked"]),
            ),
            (
                "verified".into(),
                get(&run_json, &["certificate", "verified"]),
            ),
        ]);
        let steps = run_json
            .get("steps")
            .and_then(PValue::as_arr)
            .map(|items| items.len() as i64)
            .unwrap_or(0);
        let in_process_bench = PValue::Obj(vec![
            ("iterations".into(), PValue::Int(iterations)),
            ("warmup".into(), PValue::Int(warmup)),
            (
                "certificate_digests_equal".into(),
                get(&bench_json, &["certificate_digests_equal"]),
            ),
            (
                "certificate_success".into(),
                get(&bench_json, &["certificate_success"]),
            ),
            (
                "accepted_incremental".into(),
                get(&bench_json, &["accepted_incremental"]),
            ),
            (
                "accepted_full_recompute".into(),
                get(&bench_json, &["accepted_full_recompute"]),
            ),
            ("incremental".into(), get(&bench_json, &["incremental"])),
            (
                "full_recompute".into(),
                get(&bench_json, &["full_recompute"]),
            ),
            (
                "speedup_median".into(),
                get(&bench_json, &["speedup_median"]),
            ),
            (
                "ops_reduction_factor".into(),
                get(&bench_json, &["ops_reduction_factor"]),
            ),
            (
                "process_peak_rss_kb".into(),
                get(&bench_json, &["process_peak_rss_kb"]),
            ),
        ]);
        Ok(PValue::Obj(vec![
            ("system".into(), PValue::str(system_rel)),
            ("candidates".into(), PValue::str(candidates_rel)),
            (
                "system_sha256".into(),
                PValue::str(sha256_file(&system_path)?),
            ),
            (
                "candidates_sha256".into(),
                PValue::str(sha256_file(&candidates_path)?),
            ),
            ("provenance".into(), PValue::str(provenance)),
            ("cols".into(), get(&run_json, &["cols"])),
            ("base_rows".into(), get(&run_json, &["base_rows"])),
            ("initial_rank".into(), get(&run_json, &["initial_rank"])),
            (
                "initial_nullspace_dim".into(),
                get(&run_json, &["initial_nullspace_dim"]),
            ),
            (
                "initial_in_span".into(),
                get(&run_json, &["initial_in_span"]),
            ),
            ("accepted".into(), get(&run_json, &["accepted"])),
            (
                "rejected_irrelevant".into(),
                get(&run_json, &["rejected_irrelevant"]),
            ),
            ("steps".into(), PValue::Int(steps)),
            ("final_rank".into(), get(&run_json, &["final_rank"])),
            (
                "final_nullspace_dim".into(),
                get(&run_json, &["final_nullspace_dim"]),
            ),
            ("run_ops".into(), get(&run_json, &["ops"])),
            ("certificate".into(), certificate),
            (
                "isolated_cli_peak_rss_kb".into(),
                parse_peak_rss(&run_output.stderr_lossy())
                    .map(PValue::Int)
                    .unwrap_or(PValue::Null),
            ),
            ("independent_native_arith_check".into(), native_check),
            ("in_process_bench".into(), in_process_bench),
        ]))
    })();
    let _ = fs::remove_file(&cert_path);
    result
}

fn parse_args(argv: &[String]) -> Result<(PathBuf, i64, i64), String> {
    let mut out: Option<PathBuf> = None;
    let mut iterations: i64 = 8;
    let mut warmup: i64 = 1;
    let mut i = 0usize;
    while i < argv.len() {
        let arg = &argv[i];
        let (name, value) = if let Some((name, value)) =
            arg.strip_prefix("--").and_then(|rest| rest.split_once('='))
        {
            (name.to_string(), Some(value.to_string()))
        } else if let Some(name) = arg.strip_prefix("--") {
            let value = if name == "out" || name == "iterations" || name == "warmup" {
                let Some(next) = argv.get(i + 1) else {
                    return Err(format!("argument --{name}: expected one argument"));
                };
                i += 1;
                Some(next.clone())
            } else {
                None
            };
            (name.to_string(), value)
        } else {
            return Err(format!("unrecognized arguments: {arg}"));
        };
        match name.as_str() {
            "out" => out = Some(PathBuf::from(value.unwrap_or_default())),
            "iterations" => {
                iterations = value
                    .unwrap_or_default()
                    .parse::<i64>()
                    .map_err(|_| "argument --iterations: invalid int value".to_string())?;
            }
            "warmup" => {
                warmup = value
                    .unwrap_or_default()
                    .parse::<i64>()
                    .map_err(|_| "argument --warmup: invalid int value".to_string())?;
            }
            _ => return Err(format!("unrecognized arguments: --{name}")),
        }
        i += 1;
    }
    Ok((
        out.unwrap_or_else(|| {
            repo_root().join("research/receipts/xcii734-incremental-dsfb-benchmark.json")
        }),
        iterations,
        warmup,
    ))
}

pub fn run_cli(argv: &[String]) -> i32 {
    let root = repo_root();
    let (out_path, iterations, warmup) = match parse_args(argv) {
        Ok(parsed) => parsed,
        Err(error) => {
            eprintln!("incremental_dsfb_bench: error: {error}");
            return 2;
        }
    };
    let Some(rustc) = find_in_path("rustc") else {
        eprintln!("rustc not available");
        return 1;
    };
    let tmpdir = match temp_dir("t1111612_") {
        Ok(path) => path,
        Err(error) => {
            eprintln!("{error}");
            return 1;
        }
    };
    let result = (|| -> Result<(), String> {
        let tool_bin = tmpdir.join("incremental_dsfb");
        let compile = run(
            &[
                rustc.to_string_lossy().into_owned(),
                "--edition=2021".into(),
                "-O".into(),
                root.join("tools/incremental_dsfb.rs")
                    .to_string_lossy()
                    .into_owned(),
                "-o".into(),
                tool_bin.to_string_lossy().into_owned(),
            ],
            &root,
            300,
        )?;
        if compile.exit_code != Some(0) {
            return Err(compile.stderr_lossy());
        }
        let native_bin = tmpdir.join("native_arith_check");
        let native_compile = run(
            &[
                rustc.to_string_lossy().into_owned(),
                "--edition=2021".into(),
                "-O".into(),
                root.join("tools/native_arith_check.rs")
                    .to_string_lossy()
                    .into_owned(),
                "-o".into(),
                native_bin.to_string_lossy().into_owned(),
            ],
            &root,
            300,
        )?;
        if native_compile.exit_code != Some(0) {
            return Err(native_compile.stderr_lossy());
        }
        let native_digest = sha256_file(&root.join("tools/native_arith_check.rs"))?;

        let mut results: Vec<PValue> = Vec::new();
        for (system_rel, candidates_rel, provenance) in SYSTEMS {
            let mut system_iterations = iterations;
            if system_rel.contains("net_top12") {
                system_iterations = system_iterations.min(8);
            }
            results.push(bench_one(
                &root,
                &tool_bin,
                &native_bin,
                system_rel,
                candidates_rel,
                provenance,
                system_iterations,
                warmup,
            )?);
        }
        let document = PValue::Obj(vec![
            (
                "schema".into(),
                PValue::str("tekmerion.incremental-dsfb-benchmark/1"),
            ),
            ("task".into(), PValue::str("T11.116.12")),
            ("receipt".into(), PValue::str("XCII.734")),
            ("tool".into(), PValue::str("tools/incremental_dsfb.rs")),
            (
                "tool_sha256".into(),
                PValue::str(sha256_file(&root.join("tools/incremental_dsfb.rs"))?),
            ),
            (
                "native_arith_check_path".into(),
                PValue::str("tools/native_arith_check.rs"),
            ),
            (
                "native_arith_check_sha256".into(),
                PValue::str(native_digest),
            ),
            (
                "measurement_note".into(),
                PValue::str("in_process_bench timings are from the tool's own Instant-based bench subcommand with the stated warmup/iterations.  incremental is the task-local RREF/nullspace restriction/residual-propagation engine; full_recompute is this prototype's own baseline mode that rebuilds the complete state from all rows after each accepted relationship.  isolated_cli_peak_rss_kb is VmHWM of one solve subprocess including process startup and input parsing.  No HOL/kernel timing is measured or claimed."),
            ),
            ("systems".into(), PValue::Arr(results)),
            (
                "honest_nulls".into(),
                PValue::Arr(vec![
                    PValue::str("no HOL Light or kernel timing is measured or claimed"),
                    PValue::str("full_recompute is this prototype's internal rebuilding baseline, not a historical committed solver"),
                    PValue::str("no parallel timing, cache-miss counter or allocator instrumentation is claimed"),
                    PValue::str("base fixtures with zero relationship additions are not speed-benchmarked because incremental and full recomputation both perform one build"),
                    PValue::str("task-local state means no cross-task cache or learned relationship transfer is measured or claimed"),
                ]),
            ),
        ]);
        if let Some(parent) = out_path.parent() {
            if !parent.as_os_str().is_empty() {
                fs::create_dir_all(parent)
                    .map_err(|error| format!("cannot create {}: {error}", parent.display()))?;
            }
        }
        let text = format!("{}\n", document.dumps_pretty(2, false, true));
        fs::write(&out_path, &text)
            .map_err(|error| format!("cannot write {}: {error}", out_path.display()))?;
        let size = text.as_bytes().len();
        println!("wrote {} ({size} bytes)", out_path.display());
        Ok(())
    })();
    let _ = fs::remove_dir_all(&tmpdir);
    match result {
        Ok(()) => 0,
        Err(error) => {
            eprintln!("{error}");
            1
        }
    }
}

#[allow(dead_code)]
fn exit_code_for(code: i32) -> ExitCode {
    ExitCode::from(code.clamp(0, 255) as u8)
}
