//! Bounded parity and check tests for the T11.131.3 measurement tool ports.
//!
//! All fixtures were recorded from the Python implementations while they were
//! present; these tests invoke only the native Rust binaries and run without a
//! Python runtime.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicU64, Ordering};

use tekmerion::tools::measurement_util::{read_json_str_py, PValue};

static COUNTER: AtomicU64 = AtomicU64::new(0);

struct TempDir(PathBuf);
impl TempDir {
    fn new(prefix: &str) -> TempDir {
        let n = COUNTER.fetch_add(1, Ordering::SeqCst);
        let path =
            std::env::temp_dir().join(format!("t11-131-3-{prefix}-{}-{n}", std::process::id()));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).expect("create temp dir");
        TempDir(path)
    }
    fn path(&self) -> &Path {
        &self.0
    }
}
impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn fixtures() -> PathBuf {
    repo_root().join("tests/fixtures/t11_131_3")
}

fn run_bin(bin: &str, args: &[String], cwd: &Path) -> Output {
    Command::new(bin)
        .args(args)
        .current_dir(cwd)
        .output()
        .unwrap_or_else(|e| panic!("failed to run {bin}: {e}"))
}

fn text(path: &Path) -> String {
    fs::read_to_string(path).unwrap_or_else(|e| panic!("read {}: {e}", path.display()))
}

fn stdout_str(out: &Output) -> String {
    String::from_utf8_lossy(&out.stdout).into_owned()
}
fn stderr_str(out: &Output) -> String {
    String::from_utf8_lossy(&out.stderr).into_owned()
}

/// Normalise the volatile `TODO.md` provenance metadata in report outputs.
/// The tool intentionally records the current TODO.md bytes/digest; the queue
/// changes while the porting programme is active, so parity tests compare the
/// rest of the report exactly while replacing only that recorded metadata.
fn normalize_todo_json_value(value: &mut PValue) {
    if let Some(PValue::Arr(items)) = value.get_mut("provenance") {
        for item in items.iter_mut() {
            if item.get_str("path") == Some("TODO.md") {
                item.set("bytes", PValue::int(0));
                item.set("sha256", PValue::str("<TODO>"));
            }
        }
    }
    if let Some(targets) = value.get_mut("targets_source") {
        if targets.get_str("path") == Some("TODO.md") {
            targets.set("sha256", PValue::str("<TODO>"));
        }
    }
}

fn normalized_todo_json(path: &Path) -> PValue {
    let mut value =
        read_json_str_py(&text(path)).unwrap_or_else(|e| panic!("parse {}: {e}", path.display()));
    normalize_todo_json_value(&mut value);
    value
}

fn normalized_todo_markdown(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for line in input.split_inclusive('\n') {
        if line.starts_with("| `TODO.md` |") {
            out.push_str("| `TODO.md` | normalized |\n");
        } else if line.starts_with("Targets parsed from `TODO.md`") {
            out.push_str("Targets parsed from `TODO.md` (normalized).\n");
        } else {
            out.push_str(line);
        }
    }
    out
}

fn copy_dir_files(src: &Path, dst: &Path) {
    fs::create_dir_all(dst).unwrap();
    for entry in fs::read_dir(src).unwrap() {
        let entry = entry.unwrap();
        let p = entry.path();
        let target = dst.join(p.file_name().unwrap());
        if p.is_dir() {
            copy_dir_files(&p, &target);
        } else if p.is_file() {
            fs::copy(&p, target).unwrap();
        }
    }
}

#[test]
fn rss_sampler_summarize_parity() {
    let fx = fixtures().join("rss_sampler");
    for stem in ["sample", "long"] {
        let input = fx.join(format!("{stem}.jsonl"));
        let expected_path = fx.join(format!("{stem}.expected.json"));
        let out = run_bin(
            env!("CARGO_BIN_EXE_rss_sampler"),
            &[
                "summarize".into(),
                "--input".into(),
                input.to_string_lossy().into_owned(),
            ],
            &repo_root(),
        );
        assert_eq!(out.status.code(), Some(0), "stderr: {}", stderr_str(&out));
        let actual = stdout_str(&out);
        let mut expected = text(&expected_path);
        let old_prefix = "/mnt/1tb_kingston/Tekmerion";
        let new_prefix = repo_root().to_string_lossy().into_owned();
        if old_prefix != new_prefix {
            expected = expected.replace(old_prefix, &new_prefix);
        }
        if stem == "sample" {
            // expected was recorded with the absolute fixture path; normalize
            // both sides to the current fixture path.
            let exp = read_json_str_py(&expected).unwrap();
            let act = read_json_str_py(&actual).unwrap();
            assert_eq!(act.get_str("input").map(PathBuf::from), Some(input.clone()));
            assert!(exp.get("input").is_some());
            let mut act_norm = act.clone();
            act_norm.set("input", PValue::str("NORMALIZED"));
            let mut exp_norm = exp.clone();
            exp_norm.set("input", PValue::str("NORMALIZED"));
            assert_eq!(act_norm, exp_norm, "summary mismatch for {stem}");
        } else {
            // same normalization for path field
            let exp = read_json_str_py(&expected).unwrap();
            let act = read_json_str_py(&actual).unwrap();
            let mut act_norm = act;
            act_norm.set("input", PValue::str("NORMALIZED"));
            let mut exp_norm = exp;
            exp_norm.set("input", PValue::str("NORMALIZED"));
            assert_eq!(act_norm, exp_norm, "summary mismatch for {stem}");
        }
    }
}

#[test]
fn ots_status_parity() {
    let fx = fixtures().join("ots_status");
    let root = fx.join("repo");
    let root_arg = root.to_string_lossy().into_owned();
    let json = run_bin(
        env!("CARGO_BIN_EXE_ots_status"),
        &["--root".into(), root_arg.clone(), "--json".into()],
        &repo_root(),
    );
    assert_eq!(json.status.code(), Some(0), "{}", stderr_str(&json));
    assert_eq!(stdout_str(&json), text(&fx.join("expected.json")));

    let table = run_bin(
        env!("CARGO_BIN_EXE_ots_status"),
        &["--root".into(), root_arg.clone()],
        &repo_root(),
    );
    assert_eq!(table.status.code(), Some(0), "{}", stderr_str(&table));
    assert_eq!(stdout_str(&table), text(&fx.join("expected_table.txt")));

    let check = run_bin(
        env!("CARGO_BIN_EXE_ots_status"),
        &["--root".into(), root_arg, "--check".into()],
        &repo_root(),
    );
    assert_eq!(check.status.code(), Some(0), "{}", stderr_str(&check));
    assert_eq!(stdout_str(&check), text(&fx.join("expected_check.txt")));
    assert_eq!(
        stderr_str(&check),
        text(&fx.join("expected_check_stderr.txt"))
    );
}

#[test]
fn mem_policy_fixture_cases() {
    let fx = fixtures().join("mem_policy");
    let host_prefix = fx.join("host").to_string_lossy().into_owned();
    let mut cases: Vec<PathBuf> = fs::read_dir(&fx)
        .unwrap()
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().and_then(|s| s.to_str()) == Some("json"))
        .collect();
    cases.sort();
    assert!(cases.len() >= 10, "expected at least 10 fixture cases");
    for case in cases {
        let doc = read_json_str_py(&text(&case)).unwrap();
        let stem = case.file_stem().and_then(|s| s.to_str()).unwrap_or("");
        let _host_tmp;
        let argv: Vec<String> = if stem == "reserve_cgroup_max_lt_cap" {
            let tmp = TempDir::new("mem-policy");
            let host_copy = tmp.path().join("host");
            copy_dir_files(&fx.join("host"), &host_copy);
            fs::write(host_copy.join("cgroup/user.slice/memory.max"), "1048576\n").unwrap();
            let new_host = host_copy.to_string_lossy().into_owned();
            let args = doc
                .get("argv")
                .and_then(PValue::as_arr)
                .unwrap()
                .iter()
                .map(|v| v.as_str().unwrap_or("").replace(&host_prefix, &new_host))
                .collect();
            _host_tmp = Some(tmp);
            args
        } else {
            _host_tmp = None;
            doc.get("argv")
                .and_then(PValue::as_arr)
                .unwrap()
                .iter()
                .map(|v| v.as_str().unwrap_or("").to_string())
                .collect()
        };
        let out = run_bin(env!("CARGO_BIN_EXE_mem_policy"), &argv, &repo_root());
        let expected_rc = doc.get("rc").and_then(PValue::as_i64).unwrap() as i32;
        assert_eq!(
            out.status.code(),
            Some(expected_rc),
            "case {} argv {:?} stderr {}",
            case.display(),
            argv,
            stderr_str(&out)
        );
        assert_eq!(
            stdout_str(&out),
            doc.get_str("stdout").unwrap_or(""),
            "stdout mismatch for {}",
            case.display()
        );
        assert_eq!(
            stderr_str(&out),
            doc.get_str("stderr").unwrap_or(""),
            "stderr mismatch for {}",
            case.display()
        );
    }
}

#[test]
fn tomont_memory_diagnosis_parse_parity() {
    let fx = fixtures().join("tomont");
    let tmp = TempDir::new("tomont");
    let workdir = fx.join("workdir");
    let old_workdir = "/mnt/1tb_kingston/Tekmerion/tests/fixtures/t11_131_3/tomont/workdir";
    let new_workdir = workdir.to_string_lossy().into_owned();
    let out_path = tmp.path().join("out.json");
    let out_arg = out_path.to_string_lossy().into_owned();
    let args = vec![
        "--task".to_string(),
        "arm.toy.TOY_CORRECT".to_string(),
        "--query".to_string(),
        "q".to_string(),
        "--object".to_string(),
        "o".to_string(),
        "--statement".to_string(),
        "s".to_string(),
        "--theorem".to_string(),
        "th".to_string(),
        "--manifest".to_string(),
        "m".to_string(),
        "--mc-name".to_string(),
        "mc".to_string(),
        "--exec-name".to_string(),
        "exec".to_string(),
        "--workdir".to_string(),
        new_workdir.clone(),
        "--parse-only".to_string(),
        "--out".to_string(),
        out_arg.clone(),
    ];
    let out = run_bin(
        env!("CARGO_BIN_EXE_tomont_memory_diagnosis"),
        &args,
        &repo_root(),
    );
    assert_eq!(out.status.code(), Some(0), "stderr: {}", stderr_str(&out));
    let expected_report = read_json_str_py(&text(&fx.join("expected_report.json"))).unwrap();
    let actual_report = read_json_str_py(&text(&out_path)).unwrap();
    assert_eq!(actual_report, expected_report);
    let old_out = format!("{old_workdir}/out.json");
    let expected_stdout = text(&fx.join("expected_stdout.txt")).replace(&old_out, &out_arg);
    assert_eq!(stdout_str(&out), expected_stdout);
    assert_eq!(stderr_str(&out), "");
}

#[test]
fn doctrine_progress_check_parity() {
    let fx = fixtures().join("doctrine_progress");
    let out = run_bin(
        env!("CARGO_BIN_EXE_doctrine_progress"),
        &[
            "--root".into(),
            repo_root().to_string_lossy().into_owned(),
            "--check".into(),
        ],
        &repo_root(),
    );
    assert_eq!(out.status.code(), Some(0), "stderr: {}", stderr_str(&out));
    assert_eq!(stdout_str(&out), text(&fx.join("check.stdout")));
    assert_eq!(stderr_str(&out), text(&fx.join("check.stderr")));
}

#[test]
fn research_dashboard_check_parity() {
    let fx = fixtures().join("research_dashboard");
    let out = run_bin(
        env!("CARGO_BIN_EXE_research_dashboard"),
        &[
            "--root".into(),
            repo_root().to_string_lossy().into_owned(),
            "--check".into(),
        ],
        &repo_root(),
    );
    assert_eq!(out.status.code(), Some(0), "stderr: {}", stderr_str(&out));
    assert_eq!(stdout_str(&out), text(&fx.join("check.stdout")));
    assert_eq!(stderr_str(&out), text(&fx.join("check.stderr")));
}

#[test]
fn performance_ambitions_report_parity() {
    let fx = fixtures().join("performance_ambitions_report");
    let tmp = TempDir::new("pa");
    let out_json = tmp.path().join("out.json");
    let out_md = tmp.path().join("out.md");
    let out = run_bin(
        env!("CARGO_BIN_EXE_performance_ambitions_report"),
        &[
            "--root".into(),
            repo_root().to_string_lossy().into_owned(),
            "--out-json".into(),
            out_json.to_string_lossy().into_owned(),
            "--out-md".into(),
            out_md.to_string_lossy().into_owned(),
        ],
        &repo_root(),
    );
    assert_eq!(out.status.code(), Some(0), "stderr: {}", stderr_str(&out));
    assert_eq!(
        normalized_todo_json(&out_json),
        normalized_todo_json(&fx.join("out.json"))
    );
    assert_eq!(
        normalized_todo_markdown(&text(&out_md)),
        normalized_todo_markdown(&text(&fx.join("out.md")))
    );
    let check = run_bin(
        env!("CARGO_BIN_EXE_performance_ambitions_report"),
        &[
            "--root".into(),
            repo_root().to_string_lossy().into_owned(),
            "--check".into(),
        ],
        &repo_root(),
    );
    assert_eq!(check.status.code(), Some(0), "expected fresh check rc=0");
    assert_eq!(stderr_str(&check), text(&fx.join("check.stderr")));
    assert_eq!(stdout_str(&check), text(&fx.join("check.stdout")));
}

#[test]
fn lifecycle_perf_receipt_parity() {
    let fx = fixtures().join("lifecycle_perf_receipt");
    let tmp = TempDir::new("lpr");
    let out_json = tmp.path().join("out.json");
    let out_md = tmp.path().join("out.md");
    let out = run_bin(
        env!("CARGO_BIN_EXE_lifecycle_perf_receipt"),
        &[
            "--root".into(),
            repo_root().to_string_lossy().into_owned(),
            "--out-json".into(),
            out_json.to_string_lossy().into_owned(),
            "--out-md".into(),
            out_md.to_string_lossy().into_owned(),
        ],
        &repo_root(),
    );
    assert_eq!(out.status.code(), Some(0), "stderr: {}", stderr_str(&out));
    assert_eq!(
        normalized_todo_json(&out_json),
        normalized_todo_json(&fx.join("out.json"))
    );
    assert_eq!(
        normalized_todo_markdown(&text(&out_md)),
        normalized_todo_markdown(&text(&fx.join("out.md")))
    );
    let validate = run_bin(
        env!("CARGO_BIN_EXE_lifecycle_perf_receipt"),
        &[
            "--root".into(),
            repo_root().to_string_lossy().into_owned(),
            "--validate".into(),
            "research/axis-a/lifecycle-perf-receipt.json".into(),
        ],
        &repo_root(),
    );
    assert_eq!(
        validate.status.code(),
        Some(0),
        "stderr: {}",
        stderr_str(&validate)
    );
    assert_eq!(stdout_str(&validate), text(&fx.join("validate.stdout")));
    assert_eq!(stderr_str(&validate), text(&fx.join("validate.stderr")));
    let check = run_bin(
        env!("CARGO_BIN_EXE_lifecycle_perf_receipt"),
        &[
            "--root".into(),
            repo_root().to_string_lossy().into_owned(),
            "--check".into(),
        ],
        &repo_root(),
    );
    assert_eq!(check.status.code(), Some(0), "expected fresh check rc=0");
    assert_eq!(stderr_str(&check), text(&fx.join("check.stderr")));
    assert_eq!(stdout_str(&check), text(&fx.join("check.stdout")));
}

#[test]
fn marginal_cost_parity() {
    let fx = fixtures().join("marginal_cost");
    let tmp = TempDir::new("mc");
    let out_json = tmp.path().join("out.json");
    let out_md = tmp.path().join("out.md");
    let out = run_bin(
        env!("CARGO_BIN_EXE_marginal_cost"),
        &[
            "--root".into(),
            repo_root().to_string_lossy().into_owned(),
            "--out-json".into(),
            out_json.to_string_lossy().into_owned(),
            "--out-md".into(),
            out_md.to_string_lossy().into_owned(),
        ],
        &repo_root(),
    );
    assert_eq!(out.status.code(), Some(0), "stderr: {}", stderr_str(&out));
    assert_eq!(
        text(&out_json),
        text(&repo_root().join("research/axis-a/marginal-cost.json"))
    );
    assert_eq!(
        text(&out_md),
        text(&repo_root().join("research/axis-a/marginal-cost.md"))
    );
    let check = run_bin(
        env!("CARGO_BIN_EXE_marginal_cost"),
        &[
            "--root".into(),
            repo_root().to_string_lossy().into_owned(),
            "--check".into(),
        ],
        &repo_root(),
    );
    assert_eq!(
        check.status.code(),
        Some(0),
        "stderr: {}",
        stderr_str(&check)
    );
    assert_eq!(stdout_str(&check), text(&fx.join("check.stdout")));
    assert_eq!(stderr_str(&check), text(&fx.join("check.stderr")));
}

#[test]
fn memory_ledger_parity() {
    let fx = fixtures().join("memory_ledger");
    let root = repo_root().to_string_lossy().into_owned();
    let root_arg = repo_root().join("");
    let tmp = TempDir::new("ml");
    let a = fx.join("measurement_a.json").to_string_lossy().into_owned();
    let b = fx.join("measurement_b.json").to_string_lossy().into_owned();
    let pa = fx
        .join("measurement_policy_a.json")
        .to_string_lossy()
        .into_owned();
    let pb = fx
        .join("measurement_policy_b.json")
        .to_string_lossy()
        .into_owned();
    let failure_probe = fx.join("failure_probe.txt").to_string_lossy().into_owned();
    let bin = env!("CARGO_BIN_EXE_memory_ledger");

    let ledger_json = tmp.path().join("ledger.json");
    let ledger_md = tmp.path().join("ledger.md");
    let out = run_bin(
        bin,
        &[
            "build".into(),
            "--measurement".into(),
            a.clone(),
            "--measurement".into(),
            b.clone(),
            "--out-json".into(),
            ledger_json.to_string_lossy().into_owned(),
            "--out-md".into(),
            ledger_md.to_string_lossy().into_owned(),
            "--root".into(),
            root.clone(),
        ],
        &root_arg,
    );
    assert_eq!(out.status.code(), Some(0), "stderr: {}", stderr_str(&out));
    assert_eq!(stdout_str(&out), text(&fx.join("build.stdout")));
    assert_eq!(stderr_str(&out), text(&fx.join("build.stderr")));
    assert_eq!(text(&ledger_json), text(&fx.join("ledger.expected.json")));
    assert_eq!(text(&ledger_md), text(&fx.join("ledger.expected.md")));

    let validate = run_bin(
        bin,
        &[
            "validate".into(),
            "--ledger".into(),
            ledger_json.to_string_lossy().into_owned(),
        ],
        &root_arg,
    );
    assert_eq!(validate.status.code(), Some(0));
    assert_eq!(stdout_str(&validate), text(&fx.join("validate.stdout")));
    assert_eq!(stderr_str(&validate), text(&fx.join("validate.stderr")));

    let check = run_bin(
        bin,
        &[
            "check".into(),
            "--ledger".into(),
            fx.join("ledger.expected.json")
                .to_string_lossy()
                .into_owned(),
            "--measurement".into(),
            a.clone(),
            "--measurement".into(),
            b.clone(),
            "--root".into(),
            root.clone(),
        ],
        &root_arg,
    );
    assert_eq!(
        check.status.code(),
        Some(0),
        "stderr: {}",
        stderr_str(&check)
    );
    assert_eq!(stdout_str(&check), text(&fx.join("check.stdout")));
    assert_eq!(stderr_str(&check), text(&fx.join("check.stderr")));

    let adj = run_bin(
        bin,
        &[
            "adjudicate".into(),
            "--ledger".into(),
            fx.join("ledger.expected.json")
                .to_string_lossy()
                .into_owned(),
            "--root".into(),
            root.clone(),
        ],
        &root_arg,
    );
    assert_eq!(adj.status.code(), Some(0), "stderr: {}", stderr_str(&adj));
    assert_eq!(stdout_str(&adj), text(&fx.join("adjudicate.stdout")));

    let tax_json = tmp.path().join("tax.json");
    let tax_md = tmp.path().join("tax.md");
    let tax = run_bin(
        bin,
        &[
            "taxonomy".into(),
            "--measurement".into(),
            a.clone(),
            "--out-json".into(),
            tax_json.to_string_lossy().into_owned(),
            "--out-md".into(),
            tax_md.to_string_lossy().into_owned(),
            "--failure-probe".into(),
            failure_probe,
            "--root".into(),
            root.clone(),
        ],
        &root_arg,
    );
    assert_eq!(tax.status.code(), Some(0), "stderr: {}", stderr_str(&tax));
    assert_eq!(stdout_str(&tax), text(&fx.join("taxonomy.stdout")));
    assert_eq!(text(&tax_json), text(&fx.join("taxonomy.expected.json")));
    assert_eq!(text(&tax_md), text(&fx.join("taxonomy.expected.md")));

    for (name, args, expected_json) in [
        (
            "gate_a_b",
            vec![
                "gate".to_string(),
                "--baseline-measurement".to_string(),
                a.clone(),
                "--candidate-measurement".to_string(),
                b.clone(),
                "--out-json".to_string(),
                tmp.path().join("gate.json").to_string_lossy().into_owned(),
                "--root".to_string(),
                root.clone(),
            ],
            "gate.expected.json",
        ),
        (
            "gate_stage",
            vec![
                "gate".to_string(),
                "--baseline-measurement".to_string(),
                a.clone(),
                "--candidate-measurement".to_string(),
                b.clone(),
                "--out-json".to_string(),
                tmp.path()
                    .join("gate_stage.json")
                    .to_string_lossy()
                    .into_owned(),
                "--gate-scope".to_string(),
                "runtime_stage".to_string(),
                "--root".to_string(),
                root.clone(),
            ],
            "gate_stage.expected.json",
        ),
        (
            "gate_policy",
            vec![
                "gate".to_string(),
                "--baseline-measurement".to_string(),
                pa,
                "--candidate-measurement".to_string(),
                pb,
                "--matched-policy-comparison".to_string(),
                "--out-json".to_string(),
                tmp.path()
                    .join("gate_policy.json")
                    .to_string_lossy()
                    .into_owned(),
                "--root".to_string(),
                root.clone(),
            ],
            "gate_policy.expected.json",
        ),
    ] {
        let out = run_bin(bin, &args, &root_arg);
        let expected_rc = text(&fx.join(format!("{name}.rc")))
            .trim()
            .parse::<i32>()
            .unwrap();
        assert_eq!(
            out.status.code(),
            Some(expected_rc),
            "{name} stderr: {}",
            stderr_str(&out)
        );
        assert_eq!(
            stdout_str(&out),
            text(&fx.join(format!("{name}.stdout"))),
            "{name} stdout"
        );
        assert_eq!(
            stderr_str(&out),
            text(&fx.join(format!("{name}.stderr"))),
            "{name} stderr"
        );
        let out_json_path =
            PathBuf::from(&args[args.iter().position(|x| x == "--out-json").unwrap() + 1]);
        assert_eq!(
            text(&out_json_path),
            text(&fx.join(expected_json)),
            "{name} json"
        );
    }

    let adj_gate = run_bin(
        bin,
        &[
            "adjudicate".into(),
            "--gate".into(),
            fx.join("gate.expected.json").to_string_lossy().into_owned(),
            "--root".into(),
            root.clone(),
        ],
        &root_arg,
    );
    assert_eq!(
        adj_gate.status.code(),
        Some(0),
        "stderr: {}",
        stderr_str(&adj_gate)
    );
    assert_eq!(
        stdout_str(&adj_gate),
        text(&fx.join("adjudicate_gate.stdout"))
    );
}

#[test]
fn memory_ledger_pinned_gate_and_refusal() {
    let fx = fixtures().join("memory_ledger");
    let root = repo_root().to_string_lossy().into_owned();
    let root_arg = repo_root().join("");
    let pinned =
        repo_root().join("research/receipts/t11_124_3-measurements/dev_real_p384_old_matched.json");
    let pinned_arg = pinned.to_string_lossy().into_owned();
    let bin = env!("CARGO_BIN_EXE_memory_ledger");
    let tmp = TempDir::new("ml-pin");
    let out_json = tmp.path().join("gate_pinned.json");
    let out = run_bin(
        bin,
        &[
            "gate".into(),
            "--baseline-measurement".into(),
            pinned_arg.clone(),
            "--candidate-measurement".into(),
            pinned_arg.clone(),
            "--out-json".into(),
            out_json.to_string_lossy().into_owned(),
            "--root".into(),
            root.clone(),
        ],
        &root_arg,
    );
    assert_eq!(out.status.code(), Some(0), "stderr: {}", stderr_str(&out));
    assert_eq!(stdout_str(&out), text(&fx.join("gate_pinned.stdout")));
    assert_eq!(stderr_str(&out), text(&fx.join("gate_pinned.stderr")));
    assert_eq!(text(&out_json), text(&fx.join("gate_pinned.expected.json")));

    let tampered = tmp.path().join("tampered.json");
    let mut data = fs::read(&pinned).unwrap();
    data.push(b' ');
    fs::write(&tampered, data).unwrap();
    let refusal = run_bin(
        bin,
        &[
            "gate".into(),
            "--baseline-measurement".into(),
            tampered.to_string_lossy().into_owned(),
            "--candidate-measurement".into(),
            pinned_arg,
            "--out-json".into(),
            tmp.path()
                .join("refused.json")
                .to_string_lossy()
                .into_owned(),
            "--root".into(),
            root,
        ],
        &root_arg,
    );
    assert_eq!(refusal.status.code(), Some(2));
    let err = stderr_str(&refusal);
    assert!(
        err.contains("memory_ledger: REFUSED pinned baseline: workload 'dev_real_p384'"),
        "{err}"
    );
    assert!(
        err.contains("!= pinned bcb203564e959445e0d87353e164e11502a53bdc07cc9ecf8d9ad27ea531875a"),
        "{err}"
    );
}

#[test]
fn coverage_frontier_check_parity() {
    let fx = fixtures().join("coverage_frontier");
    let out = run_bin(
        env!("CARGO_BIN_EXE_coverage_frontier"),
        &[
            "--root".into(),
            repo_root().to_string_lossy().into_owned(),
            "--check".into(),
        ],
        &repo_root(),
    );
    assert_eq!(out.status.code(), Some(0), "stderr: {}", stderr_str(&out));
    assert_eq!(stdout_str(&out), text(&fx.join("check.stdout")));
    assert_eq!(stderr_str(&out), text(&fx.join("check.stderr")));
}

#[test]
fn coverage_frontier_metamorphic_check_parity() {
    let fx = fixtures().join("coverage_frontier_metamorphic");
    let out = run_bin(
        env!("CARGO_BIN_EXE_coverage_frontier_metamorphic"),
        &[
            "--root".into(),
            repo_root().to_string_lossy().into_owned(),
            "--check".into(),
        ],
        &repo_root(),
    );
    assert_eq!(out.status.code(), Some(0), "stderr: {}", stderr_str(&out));
    assert_eq!(stdout_str(&out), text(&fx.join("check.stdout")));
    assert_eq!(stderr_str(&out), text(&fx.join("check.stderr")));
}
