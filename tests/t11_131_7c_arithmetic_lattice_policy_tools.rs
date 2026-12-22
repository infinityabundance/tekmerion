//! T11.131.7c integration tests: native Rust ports of the arithmetic core,
//! product-lattice, linear-certificate, benchmark, acceleration-policy and
//! attempt-budget tools.
//!
//! Fixtures under `tests/fixtures/t11_131_7c/` were recorded from the Python
//! prototypes before the port; these tests invoke only native Rust binaries and
//! run without a Python runtime. Write-mode tests operate on temporary files or
//! temporary copies; no proof/kernel/HOL build, network or protected path is
//! touched.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicU64, Ordering};

static COUNTER: AtomicU64 = AtomicU64::new(0);

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn fixtures() -> PathBuf {
    repo_root().join("tests/fixtures/t11_131_7c")
}

fn temp_dir(tag: &str) -> PathBuf {
    let path = std::env::temp_dir().join(format!(
        "tekmerion-t11-131-7c-{tag}-{}-{}",
        std::process::id(),
        COUNTER.fetch_add(1, Ordering::SeqCst)
    ));
    let _ = fs::remove_dir_all(&path);
    fs::create_dir_all(&path).unwrap();
    fs::canonicalize(&path).unwrap_or(path)
}

fn copy_dir(source: &Path, destination: &Path) {
    fs::create_dir_all(destination).unwrap();
    for entry in
        fs::read_dir(source).unwrap_or_else(|error| panic!("read {}: {error}", source.display()))
    {
        let entry = entry.unwrap();
        let target = destination.join(entry.file_name());
        if entry.path().is_dir() {
            copy_dir(&entry.path(), &target);
        } else {
            fs::copy(entry.path(), &target).unwrap();
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                let mut permissions = fs::metadata(&target).unwrap().permissions();
                permissions.set_mode(0o755);
                fs::set_permissions(&target, permissions).unwrap();
            }
        }
    }
}

fn fixture_text(rel: &str) -> String {
    let path = fixtures().join(rel);
    fs::read_to_string(&path).unwrap_or_else(|error| panic!("fixture {}: {error}", path.display()))
}

fn fixture_bytes(rel: &str) -> Vec<u8> {
    let path = fixtures().join(rel);
    fs::read(&path).unwrap_or_else(|error| panic!("fixture {}: {error}", path.display()))
}

fn rc_file(rel: &str) -> i32 {
    fixture_text(rel)
        .trim()
        .parse()
        .unwrap_or_else(|_| panic!("bad rc fixture {rel}"))
}

fn stdout(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

fn run_bin_clean(bin: &str, args: &[&str], cwd: &Path, envs: &[(&str, String)]) -> Output {
    let mut command = Command::new(bin);
    command.args(args).current_dir(cwd);
    command.env_remove("TEKMERION_REPO_ROOT");
    for (key, value) in envs {
        command.env(key, value);
    }
    command
        .output()
        .unwrap_or_else(|error| panic!("running {bin}: {error}"))
}

fn assert_case(bin: &str, args: &[&str], expected_rel_base: &str) {
    let root = repo_root();
    let output = run_bin_clean(bin, args, &root, &[]);
    let want_rc = rc_file(&format!("{expected_rel_base}.rc"));
    assert_eq!(
        output.status.code(),
        Some(want_rc),
        "rc mismatch for {args:?}; stderr={}",
        stderr(&output)
    );
    assert_eq!(
        stdout(&output),
        fixture_text(&format!("{expected_rel_base}.stdout")),
        "stdout mismatch for {args:?}"
    );
    assert_eq!(
        stderr(&output),
        fixture_text(&format!("{expected_rel_base}.stderr")),
        "stderr mismatch for {args:?}"
    );
}

// ---------------------------------------------------------------------------
// modular_arith
// ---------------------------------------------------------------------------

#[test]
fn modular_arith_parity_and_refusals() {
    let bin = env!("CARGO_BIN_EXE_modular_arith");
    let root = repo_root();
    let dir = "tests/fixtures/t11_131_7c/modular_arith";
    let fixture = format!("{dir}/cases.json");

    // Full compact fixture run: byte-identical report.
    let output = run_bin_clean(bin, &["run", &fixture], &root, &[]);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    assert_eq!(
        stdout(&output).as_bytes(),
        fixture_bytes("modular_arith/expected_run_report.json")
    );
    assert_eq!(stderr(&output), "");

    let report = format!("{dir}/expected_run_report.json");
    let output = run_bin_clean(bin, &["verify", &report], &root, &[]);
    assert_eq!(output.status.code(), Some(0));
    assert_eq!(
        stdout(&output),
        fixture_text("modular_arith/expected_verify_stdout.txt")
    );

    let output = run_bin_clean(
        bin,
        &[
            "identify",
            "170141183460469231731687303715884105715",
            "--base",
            "18446744073709551616",
            "--radix-bits",
            "128",
        ],
        &root,
        &[],
    );
    assert_eq!(output.status.code(), Some(0));
    assert_eq!(
        stdout(&output),
        fixture_text("modular_arith/expected_identify_stdout.txt")
    );

    let ok_req = format!("{dir}/request_ok.json");
    let output = run_bin_clean(bin, &["execute", &ok_req], &root, &[]);
    assert_eq!(output.status.code(), Some(0));
    assert_eq!(
        stdout(&output),
        fixture_text("modular_arith/expected_execute_ok_stdout.txt")
    );
    assert_eq!(stderr(&output), "");

    let refused_req = format!("{dir}/request_refused.json");
    let output = run_bin_clean(bin, &["execute", &refused_req], &root, &[]);
    assert_eq!(output.status.code(), Some(3));
    assert_eq!(
        stdout(&output),
        fixture_text("modular_arith/expected_execute_refused_stdout.txt")
    );
    assert_eq!(stderr(&output), "");

    for name in ["duplicate_key", "float_value", "malformed"] {
        let req = format!("{dir}/{name}.json");
        let output = run_bin_clean(bin, &["execute", &req], &root, &[]);
        assert_eq!(output.status.code(), Some(1), "case {name}");
        assert_eq!(stdout(&output), "");
        assert_eq!(
            stderr(&output),
            fixture_text(&format!("modular_arith/expected_{name}_stderr.txt")),
            "stderr parity for {name}"
        );
    }

    let output = run_bin_clean(
        bin,
        &["identify", "nope", "--base", "10", "--radix-bits", "8"],
        &root,
        &[],
    );
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(stdout(&output), "");
    assert_eq!(
        stderr(&output),
        fixture_text("modular_arith/expected_bad_identify_stderr.txt")
    );

    // Path guard refuses a .ml input path before opening it.
    let forbidden = format!("{dir}/forbidden.ml");
    let output = run_bin_clean(bin, &["run", &forbidden], &root, &[]);
    assert_eq!(output.status.code(), Some(1));
    let err = stderr(&output);
    assert!(
        err.starts_with("modular_arith: REFUSED ForbiddenInputPath "),
        "{err}"
    );
    assert!(err.contains("\"reason\":\"ml_file\""), "{err}");
    assert!(err.contains("forbidden.ml"), "{err}");

    let output = run_bin_clean(bin, &["--check"], &root, &[]);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    assert_eq!(
        stdout(&output),
        "modular_arith: OK (cases=90 ok=74 refused=16 ops=11 kinds=10)\n"
    );
}

// ---------------------------------------------------------------------------
// linear_bound_cert
// ---------------------------------------------------------------------------

#[test]
fn linear_bound_cert_parity_and_refusals() {
    let bin = env!("CARGO_BIN_EXE_linear_bound_cert");
    let root = repo_root();
    let temp = temp_dir("linear-bound");
    let dir = "tests/fixtures/t11_131_7c/linear_bound_cert";
    let cases = format!("{dir}/cases.json");

    let output = run_bin_clean(bin, &["run", &cases], &root, &[]);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    assert_eq!(
        stdout(&output).as_bytes(),
        fixture_bytes("linear_bound_cert/expected_run_report.json")
    );
    assert_eq!(stderr(&output), "");

    let report = format!("{dir}/expected_run_report.json");
    let output = run_bin_clean(bin, &["verify-report", &report], &root, &[]);
    assert_eq!(output.status.code(), Some(0));
    assert_eq!(
        stdout(&output),
        fixture_text("linear_bound_cert/expected_verify_report_stdout.txt")
    );

    let system = format!("{dir}/folded_correction_quotient.system");
    let cert_path = temp.join("cert.txt");
    let cert_str = cert_path.to_string_lossy().into_owned();
    let output = run_bin_clean(bin, &["solve", &system, "--out", &cert_str], &root, &[]);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    assert_eq!(
        stdout(&output),
        fixture_text("linear_bound_cert/expected_solve_plain_stdout.txt")
    );
    assert_eq!(stderr(&output), "");
    assert_eq!(
        fs::read(&cert_path).unwrap(),
        fixture_bytes("linear_bound_cert/expected_cert.txt")
    );

    let output = run_bin_clean(bin, &["solve", &system, "--json"], &root, &[]);
    assert_eq!(output.status.code(), Some(0));
    assert_eq!(
        stdout(&output),
        fixture_text("linear_bound_cert/expected_solve_json_stdout.txt")
    );

    let expected_cert = format!("{dir}/expected_cert.txt");
    let output = run_bin_clean(bin, &["verify", &expected_cert], &root, &[]);
    assert_eq!(output.status.code(), Some(0));
    assert_eq!(
        stdout(&output),
        fixture_text("linear_bound_cert/expected_verify_plain_stdout.txt")
    );

    let output = run_bin_clean(bin, &["verify", &expected_cert, "--json"], &root, &[]);
    assert_eq!(output.status.code(), Some(0));
    assert_eq!(
        stdout(&output),
        fixture_text("linear_bound_cert/expected_verify_json_stdout.txt")
    );

    let output = run_bin_clean(bin, &["native", &expected_cert], &root, &[]);
    assert_eq!(output.status.code(), Some(0));
    assert_eq!(
        stdout(&output),
        fixture_text("linear_bound_cert/expected_native_stdout.txt")
    );

    let infeasible = format!("{dir}/infeasible_inequalities.system");
    let output = run_bin_clean(bin, &["solve", &infeasible], &root, &[]);
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(
        stdout(&output),
        fixture_text("linear_bound_cert/expected_solve_infeasible_plain_stdout.txt")
    );
    let output = run_bin_clean(bin, &["solve", &infeasible, "--json"], &root, &[]);
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(
        stdout(&output),
        fixture_text("linear_bound_cert/expected_solve_infeasible_json_stdout.txt")
    );

    let missing = temp.join("missing.txt");
    let missing_str = missing.to_string_lossy().into_owned();
    let output = run_bin_clean(bin, &["verify", &missing_str], &root, &[]);
    assert_eq!(output.status.code(), Some(2));
    assert_eq!(
        stdout(&output),
        format!("REFUSED MissingCertificate: {{\"path\":\"{missing_str}\"}}\n")
    );

    let tampered = temp.join("tampered.txt");
    let cert_text = fixture_text("linear_bound_cert/expected_cert.txt");
    fs::write(&tampered, cert_text.replace("<=", "<")).unwrap();
    let tampered_str = tampered.to_string_lossy().into_owned();
    let output = run_bin_clean(bin, &["verify", &tampered_str], &root, &[]);
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(
        stdout(&output),
        fixture_text("linear_bound_cert/expected_verify_tampered_stdout.txt")
    );

    let output = run_bin_clean(bin, &["--check"], &root, &[]);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    assert_eq!(
        stdout(&output),
        "linear_bound_cert: OK (cases=11 certified=6 refused=5 refusal_kinds=3)\n"
    );
    let _ = fs::remove_dir_all(temp);
}

// ---------------------------------------------------------------------------
// product_lattice
// ---------------------------------------------------------------------------

#[test]
fn product_lattice_recognize_parity_and_check() {
    let bin = env!("CARGO_BIN_EXE_product_lattice");
    let root = repo_root();
    let dir = "tests/fixtures/t11_131_7c/product_lattice";
    let cases: &[(&str, &str)] = &[
        ("recognized", "schoolbook_arm_n3"),
        ("recognized", "schoolbook_x86_n3"),
        ("recognized", "comba_arm_n3"),
        ("recognized", "square_arm_n3"),
        ("recognized", "independent_carry_arm_n3"),
        ("recognized", "interleaved_arm_n3"),
        ("negative", "adversarial_comment"),
        ("negative", "malformed_missing_operand"),
        ("negative", "unaligned_load"),
        ("negative", "unsupported_mnemonic"),
        ("negative", "duplicate_term"),
        ("negative", "noncontiguous_family"),
    ];
    for (group, name) in cases {
        let path = format!("{dir}/{group}/{name}.S");
        let output = run_bin_clean(bin, &["recognize", &path], &root, &[]);
        let want_rc = rc_file(&format!("product_lattice/{name}.rc.txt"));
        assert_eq!(output.status.code(), Some(want_rc), "case {name}");
        assert_eq!(
            stdout(&output),
            fixture_text(&format!("product_lattice/{name}.stdout.json")),
            "stdout parity for {name}"
        );
        assert_eq!(stderr(&output), "", "stderr for {name}");
    }

    let output = run_bin_clean(bin, &["--check"], &root, &[]);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    assert_eq!(
        stdout(&output),
        "product_lattice: OK (fixtures=30 recognized=16 refused=14 schedules={'comba': 2, 'independent_carry': 1, 'interleaved': 1, 'schoolbook': 12} architectures={'arm64': 15, 'x86_64': 1} kinds={'rectangular': 14, 'square': 2})\n"
    );
}

// ---------------------------------------------------------------------------
// Benchmark harnesses (bounded, deterministic stubs only)
// ---------------------------------------------------------------------------

fn stub_path(bin_dir: &Path) -> String {
    format!("{}:/usr/bin:/bin", bin_dir.display())
}

fn host_normalized(text: &str) -> String {
    let mut out: Vec<String> = Vec::new();
    for line in text.lines() {
        if line.contains("\"available_memory_mb\":") || line.contains("\"cpu_count\":") {
            if let Some(colon) = line.find(':') {
                let suffix = if line.trim_end().ends_with(',') {
                    ","
                } else {
                    ""
                };
                out.push(format!("{}: 0{suffix}", &line[..colon]));
                continue;
            }
        }
        out.push(line.to_string());
    }
    format!("{}\n", out.join("\n"))
}

fn expected_stdout_with_out(rel: &str, out_str: &str) -> String {
    let expected = fixture_text(rel);
    let (first, rest) = expected.split_once('\n').unwrap_or((&expected, ""));
    let suffix = first
        .find(" bytes=")
        .map(|idx| &first[idx..])
        .or_else(|| first.find(" (").map(|idx| &first[idx..]))
        .unwrap_or("");
    let rebuilt_first = format!("wrote {out_str}{suffix}");
    if rest.is_empty() {
        format!("{rebuilt_first}\n")
    } else {
        format!("{rebuilt_first}\n{rest}")
    }
}

#[test]
fn tiered_exact_arith_bench_stub_parity_and_refusals() {
    let bin = env!("CARGO_BIN_EXE_tiered_exact_arith_bench");
    let root = repo_root();
    let fix = fixtures().join("tiered_exact_arith_bench");
    let temp = temp_dir("tiered-bench");
    let bin_dir = temp.join("bin");
    copy_dir(&fix.join("bin"), &bin_dir);
    let path_value = stub_path(&bin_dir);
    let out_path = temp.join("report.json");
    let out_str = out_path.to_string_lossy().into_owned();
    let output = run_bin_clean(
        bin,
        &["--out", &out_str, "--iterations", "2", "--warmup", "0"],
        &root,
        &[("PATH", path_value.clone())],
    );
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    assert_eq!(
        fs::read(&out_path).unwrap(),
        fixture_bytes("tiered_exact_arith_bench/expected_report.json")
    );
    assert_eq!(
        stdout(&output),
        expected_stdout_with_out("tiered_exact_arith_bench/expected_stdout.txt", &out_str)
    );
    assert_eq!(stderr(&output), "");

    // Missing rustc on PATH: refused with exit 1, no output written.
    let empty = temp.join("empty");
    fs::create_dir_all(&empty).unwrap();
    let missing_out = temp.join("missing.json");
    let output = run_bin_clean(
        bin,
        &["--out", &missing_out.to_string_lossy(), "--iterations", "1"],
        &root,
        &[("PATH", empty.to_string_lossy().into_owned())],
    );
    assert_eq!(output.status.code(), Some(1));
    assert!(stderr(&output).contains("rustc is not available"));
    assert!(!missing_out.exists());

    let output = run_bin_clean(
        bin,
        &["--iterations", "not-an-int"],
        &root,
        &[("PATH", path_value)],
    );
    assert_eq!(output.status.code(), Some(2));
    let _ = fs::remove_dir_all(temp);
}

#[test]
fn sparse_linear_bench_stub_parity_and_refusals() {
    let bin = env!("CARGO_BIN_EXE_sparse_linear_bench");
    let root = repo_root();
    let fix = fixtures().join("sparse_linear_bench");
    let temp = temp_dir("sparse-bench");
    let bin_dir = temp.join("bin");
    copy_dir(&fix.join("bin"), &bin_dir);
    let path_value = stub_path(&bin_dir);
    let out_path = temp.join("report.json");
    let out_str = out_path.to_string_lossy().into_owned();
    let output = run_bin_clean(
        bin,
        &["--out", &out_str, "--iterations", "2", "--warmup", "0"],
        &root,
        &[("PATH", path_value.clone())],
    );
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    assert_eq!(
        fs::read(&out_path).unwrap(),
        fixture_bytes("sparse_linear_bench/expected_report.json")
    );
    assert_eq!(
        stdout(&output),
        expected_stdout_with_out("sparse_linear_bench/expected_stdout.txt", &out_str)
    );
    assert_eq!(stderr(&output), "");

    let empty = temp.join("empty");
    fs::create_dir_all(&empty).unwrap();
    let output = run_bin_clean(
        bin,
        &[
            "--out",
            &temp.join("missing.json").to_string_lossy(),
            "--iterations",
            "1",
        ],
        &root,
        &[("PATH", empty.to_string_lossy().into_owned())],
    );
    assert_eq!(output.status.code(), Some(1));
    assert!(stderr(&output).contains("rustc not available"));
    let _ = fs::remove_dir_all(temp);
}

#[test]
fn bounded_parallel_bench_stub_parity_and_refusals() {
    let bin = env!("CARGO_BIN_EXE_bounded_parallel_bench");
    let root = repo_root();
    let fix = fixtures().join("bounded_parallel_bench");
    let temp = temp_dir("bounded-bench");
    let bin_dir = temp.join("bin");
    copy_dir(&fix.join("bin"), &bin_dir);
    let path_value = stub_path(&bin_dir);
    let out_path = temp.join("report.json");
    let out_str = out_path.to_string_lossy().into_owned();
    let output = run_bin_clean(
        bin,
        &["--out", &out_str, "--iterations", "2", "--warmup", "0"],
        &root,
        &[("PATH", path_value.clone())],
    );
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    let actual = fs::read_to_string(&out_path).unwrap();
    let expected = fixture_text("bounded_parallel_bench/expected_report.json");
    assert_eq!(host_normalized(&actual), host_normalized(&expected));
    // Host fields are live host-dependent values but structurally typed.
    assert!(actual.contains("\"available_memory_mb\": "));
    assert!(actual.contains("\"cpu_count\": "));
    // The first line reports the serialized report byte count. The report
    // contains live host fields (available_memory_mb/cpu_count), so that
    // count changes with the host's digit width while the rest of the report
    // is identical modulo those host fields (host_normalized above). Check
    // the printed count equals the actual report size, then compare the rest
    // of stdout byte-for-byte against the recorded fixture.
    let actual_report_len = fs::metadata(&out_path).unwrap().len();
    let expected_stdout =
        expected_stdout_with_out("bounded_parallel_bench/expected_stdout.txt", &out_str);
    let (expected_first, expected_rest) = expected_stdout
        .split_once('\n')
        .unwrap_or((&expected_stdout, ""));
    let expected_prefix = expected_first
        .split_once(" bytes=")
        .map(|(prefix, _)| prefix)
        .unwrap_or("wrote ");
    let expected_body = format!("wrote {out_str} bytes={actual_report_len}");
    let actual_stdout = stdout(&output);
    let (actual_first, actual_rest) = actual_stdout
        .split_once('\n')
        .unwrap_or((&actual_stdout, ""));
    assert_eq!(actual_first, expected_body, "printed report byte count");
    assert_eq!(actual_first.starts_with(expected_prefix), true);
    assert_eq!(actual_rest, expected_rest);
    assert_eq!(stderr(&output), "");

    let empty = temp.join("empty");
    fs::create_dir_all(&empty).unwrap();
    let output = run_bin_clean(
        bin,
        &[
            "--out",
            &temp.join("missing.json").to_string_lossy(),
            "--iterations",
            "1",
        ],
        &root,
        &[("PATH", empty.to_string_lossy().into_owned())],
    );
    assert_eq!(output.status.code(), Some(1));
    assert!(stderr(&output).contains("rustc is not available"));
    let _ = fs::remove_dir_all(temp);
}

// ---------------------------------------------------------------------------
// acceleration_policy
// ---------------------------------------------------------------------------

#[test]
fn acceleration_policy_parity_and_refusals() {
    let bin = env!("CARGO_BIN_EXE_acceleration_policy");
    let root = repo_root();
    let d = "tests/fixtures/t11_131_7c/acceleration_policy";

    // validate: byte-equal stdout to Python.
    let output = run_bin_clean(bin, &["validate"], &root, &[]);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    assert_eq!(
        stdout(&output),
        fixture_text("acceleration_policy/expected_validate_stdout.json")
    );

    let cases: &[(&str, Vec<String>)] = &[
        (
            "check_entry_ok",
            vec![
                "check-entry".into(),
                "--entry".into(),
                format!("{d}/entry_ok.json"),
                "--mode".into(),
                "sealed".into(),
                "--task-id".into(),
                "task-a".into(),
            ],
        ),
        (
            "check_entry_prohibited",
            vec![
                "check-entry".into(),
                "--entry".into(),
                format!("{d}/entry_prohibited_tag.json"),
                "--mode".into(),
                "sealed".into(),
                "--task-id".into(),
                "task-a".into(),
            ],
        ),
        (
            "check_entry_bad_source",
            vec![
                "check-entry".into(),
                "--entry".into(),
                format!("{d}/entry_bad_source.json"),
                "--mode".into(),
                "sealed".into(),
            ],
        ),
        (
            "check_entry_cross_task",
            vec![
                "check-entry".into(),
                "--entry".into(),
                format!("{d}/entry_ok.json"),
                "--mode".into(),
                "sealed".into(),
                "--task-id".into(),
                "task-b".into(),
            ],
        ),
        (
            "check_isolation_ok",
            vec![
                "check-isolation".into(),
                "--request".into(),
                format!("{d}/isolation_ok.json"),
                "--mode".into(),
                "sealed".into(),
            ],
        ),
        (
            "check_isolation_inherited",
            vec![
                "check-isolation".into(),
                "--request".into(),
                format!("{d}/isolation_inherited_fd.json"),
                "--mode".into(),
                "sealed".into(),
            ],
        ),
        (
            "check_isolation_shared_temp",
            vec![
                "check-isolation".into(),
                "--request".into(),
                format!("{d}/isolation_shared_temp.json"),
                "--mode".into(),
                "sealed".into(),
            ],
        ),
        (
            "check_isolation_env",
            vec![
                "check-isolation".into(),
                "--request".into(),
                format!("{d}/isolation_env_attack.json"),
                "--mode".into(),
                "sealed".into(),
            ],
        ),
        (
            "check_isolation_channel",
            vec![
                "check-isolation".into(),
                "--request".into(),
                format!("{d}/isolation_channel.json"),
                "--mode".into(),
                "sealed".into(),
            ],
        ),
        (
            "check_isolation_overlap",
            vec![
                "check-isolation".into(),
                "--request".into(),
                format!("{d}/isolation_overlap.json"),
                "--mode".into(),
                "sealed".into(),
            ],
        ),
        (
            "check_env_ok",
            vec![
                "check-env".into(),
                "--mode".into(),
                "sealed".into(),
                "PATH=/usr/bin:/bin".into(),
                "HOME=/tmp".into(),
            ],
        ),
        (
            "check_env_prohibited_var",
            vec![
                "check-env".into(),
                "--mode".into(),
                "sealed".into(),
                "LD_PRELOAD=/tmp/x".into(),
            ],
        ),
        (
            "check_env_theorem",
            vec![
                "check-env".into(),
                "--mode".into(),
                "sealed".into(),
                "PATH=/tmp/DEV_B64_EQ".into(),
            ],
        ),
        (
            "check_env_token",
            vec![
                "check-env".into(),
                "--mode".into(),
                "sealed".into(),
                "PATH=/tmp/TEKMERION_PRELOADED_IMAGE_MARKER_V1".into(),
            ],
        ),
        (
            "check_manifest_ok",
            vec![
                "check-manifest".into(),
                "--manifest".into(),
                "research/sealed/sealed-clean/manifest.arm.json".into(),
            ],
        ),
        (
            "check_bad_mode",
            vec![
                "check-env".into(),
                "--mode".into(),
                "bogus".into(),
                "PATH=/bin".into(),
            ],
        ),
    ];
    for (name, args) in cases {
        let args_ref: Vec<&str> = args.iter().map(|s| s.as_str()).collect();
        assert_case(bin, &args_ref, &format!("acceleration_policy/{name}"));
    }

    // Tampered manifest refuse via CLI.
    let temp = temp_dir("accel-manifest");
    let tampered = temp.join("manifest.arm.json");
    let mut bytes = fs::read(root.join("research/sealed/sealed-clean/manifest.arm.json")).unwrap();
    bytes.push(b' ');
    fs::write(&tampered, &bytes).unwrap();
    let tampered_str = tampered.to_string_lossy().into_owned();
    let output = run_bin_clean(
        bin,
        &["check-manifest", "--manifest", &tampered_str],
        &root,
        &[],
    );
    assert_eq!(output.status.code(), Some(3));
    assert!(
        stderr(&output).contains("acceleration_policy: refused reason=manifest-sha256-mismatch"),
        "{}",
        stderr(&output)
    );

    // Firing control: report byte-identical to recorded Python report.
    let workdir = temp.join("firing");
    let report_path = temp.join("firing-report.json");
    let report_str = report_path.to_string_lossy().into_owned();
    let output = run_bin_clean(
        bin,
        &[
            "firing-control",
            "--workdir",
            &workdir.to_string_lossy(),
            "--out",
            &report_str,
        ],
        &root,
        &[],
    );
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    assert_eq!(
        stdout(&output),
        fixture_text("acceleration_policy/expected_firing_stdout.txt")
    );
    assert_eq!(stderr(&output), "");
    assert_eq!(
        fs::read(&report_path).unwrap(),
        fixture_bytes("acceleration_policy/expected_firing_report.json")
    );
    let _ = fs::remove_dir_all(temp);
}

// ---------------------------------------------------------------------------
// attempt_budget
// ---------------------------------------------------------------------------

#[test]
fn attempt_budget_parity_and_refusals() {
    let bin = env!("CARGO_BIN_EXE_attempt_budget");
    let root = repo_root();
    let d = "tests/fixtures/t11_131_7c/attempt_budget";

    let cases: &[(&str, Vec<String>)] = &[
        (
            "validate_protocol_ok",
            vec![
                "validate-protocol".into(),
                "--protocol".into(),
                format!("{d}/protocol.json"),
            ],
        ),
        (
            "validate_protocol_bad",
            vec![
                "validate-protocol".into(),
                "--protocol".into(),
                format!("{d}/protocol_bad.json"),
            ],
        ),
        (
            "prereg_targets",
            vec![
                "validate-preregistration".into(),
                "--preregistration".into(),
                format!("{d}/prereg_targets.json"),
            ],
        ),
        (
            "prereg_global",
            vec![
                "validate-preregistration".into(),
                "--preregistration".into(),
                format!("{d}/prereg_global.json"),
            ],
        ),
        (
            "prereg_object_budget",
            vec![
                "validate-preregistration".into(),
                "--preregistration".into(),
                format!("{d}/prereg_object_budget.json"),
            ],
        ),
        (
            "prereg_conflict",
            vec![
                "validate-preregistration".into(),
                "--preregistration".into(),
                format!("{d}/prereg_conflict.json"),
            ],
        ),
        (
            "prereg_unlimited",
            vec![
                "validate-preregistration".into(),
                "--preregistration".into(),
                format!("{d}/prereg_unlimited.json"),
            ],
        ),
        (
            "prereg_zero",
            vec![
                "validate-preregistration".into(),
                "--preregistration".into(),
                format!("{d}/prereg_zero.json"),
            ],
        ),
        (
            "prereg_missing",
            vec![
                "validate-preregistration".into(),
                "--preregistration".into(),
                format!("{d}/prereg_missing.json"),
            ],
        ),
        (
            "prereg_target_missing",
            vec![
                "validate-preregistration".into(),
                "--preregistration".into(),
                format!("{d}/prereg_target_missing.json"),
                "--target".into(),
                "task-a".into(),
            ],
        ),
        (
            "ledger_ok",
            vec![
                "check-ledger".into(),
                "--ledger".into(),
                format!("{d}/ledgers/ledger_ok.json"),
                "--budget".into(),
                "1".into(),
            ],
        ),
        (
            "ledger_ok_prereg",
            vec![
                "check-ledger".into(),
                "--ledger".into(),
                format!("{d}/ledgers/ledger_ok.json"),
                "--preregistration".into(),
                format!("{d}/prereg_one.json"),
            ],
        ),
        (
            "ledger_failed",
            vec![
                "check-ledger".into(),
                "--ledger".into(),
                format!("{d}/ledgers/ledger_failed.json"),
                "--budget".into(),
                "1".into(),
            ],
        ),
        (
            "ledger_missing_failure_info",
            vec![
                "check-ledger".into(),
                "--ledger".into(),
                format!("{d}/ledgers/ledger_missing_failure_info.json"),
                "--budget".into(),
                "1".into(),
            ],
        ),
        (
            "ledger_missing_transcript",
            vec![
                "check-ledger".into(),
                "--ledger".into(),
                format!("{d}/ledgers/ledger_missing_transcript.json"),
                "--budget".into(),
                "1".into(),
            ],
        ),
        (
            "ledger_missing_transcript_allowed",
            vec![
                "check-ledger".into(),
                "--ledger".into(),
                format!("{d}/ledgers/ledger_missing_transcript.json"),
                "--budget".into(),
                "1".into(),
                "--allow-missing-transcript".into(),
            ],
        ),
        (
            "ledger_budget_increase",
            vec![
                "check-ledger".into(),
                "--ledger".into(),
                format!("{d}/ledgers/ledger_budget_increase.json"),
                "--budget".into(),
                "1".into(),
            ],
        ),
        (
            "ledger_budget_mismatch",
            vec![
                "check-ledger".into(),
                "--ledger".into(),
                format!("{d}/ledgers/ledger_budget_mismatch.json"),
                "--budget".into(),
                "1".into(),
            ],
        ),
        (
            "ledger_budget_mismatch2",
            vec![
                "check-ledger".into(),
                "--ledger".into(),
                format!("{d}/ledgers/ledger_ok.json"),
                "--budget".into(),
                "2".into(),
            ],
        ),
        (
            "ledger_overspend",
            vec![
                "check-ledger".into(),
                "--ledger".into(),
                format!("{d}/ledgers/ledger_overspend.json"),
                "--budget".into(),
                "1".into(),
            ],
        ),
        (
            "ledger_no_budget",
            vec![
                "check-ledger".into(),
                "--ledger".into(),
                format!("{d}/ledgers/ledger_ok.json"),
            ],
        ),
        (
            "ledger_missing_file",
            vec![
                "check-ledger".into(),
                "--ledger".into(),
                format!("{d}/ledgers/nope.json"),
                "--budget".into(),
                "1".into(),
            ],
        ),
        (
            "ledger_target_mismatch",
            vec![
                "check-ledger".into(),
                "--ledger".into(),
                format!("{d}/ledgers/ledger_ok.json"),
                "--budget".into(),
                "1".into(),
                "--target".into(),
                "task-b".into(),
            ],
        ),
        (
            "ledger_prereg_unlimited",
            vec![
                "check-ledger".into(),
                "--ledger".into(),
                format!("{d}/ledgers/ledger_ok.json"),
                "--preregistration".into(),
                format!("{d}/prereg_unlimited.json"),
            ],
        ),
    ];
    for (name, args) in cases {
        let args_ref: Vec<&str> = args.iter().map(|s| s.as_str()).collect();
        assert_case(bin, &args_ref, &format!("attempt_budget/expected_{name}"));
    }

    // Committed table check stdout matches recorded Python output.
    let output = run_bin_clean(bin, &["table", "--check"], &root, &[]);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    assert_eq!(
        stdout(&output),
        fixture_text("attempt_budget/expected_table_check.stdout")
    );
    assert_eq!(stderr(&output), "");

    // Write mode into temp files reproduces the committed table bytes.
    let temp = temp_dir("attempt-table");
    let json_path = temp.join("table.json");
    let md_path = temp.join("table.md");
    let json_str = json_path.to_string_lossy().into_owned();
    let md_str = md_path.to_string_lossy().into_owned();
    let output = run_bin_clean(
        bin,
        &["table", "--write", "--json", &json_str, "--md", &md_str],
        &root,
        &[],
    );
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    assert!(
        stdout(&output).starts_with("attempt_budget_table: wrote rows=20 attempts=19 closes=5 ")
    );
    assert_eq!(
        fs::read(&json_path).unwrap(),
        fs::read(root.join("research/axis-a/kernel-attempt-budget-table.json")).unwrap()
    );
    assert_eq!(
        fs::read(&md_path).unwrap(),
        fs::read(root.join("research/axis-a/kernel-attempt-budget-table.md")).unwrap()
    );
    let _ = fs::remove_dir_all(temp);
}

// ---------------------------------------------------------------------------
// Fixture hygiene
// ---------------------------------------------------------------------------

#[test]
fn fixtures_are_compact_and_contain_no_python() {
    fn walk(dir: &Path, files: &mut Vec<PathBuf>) {
        for entry in fs::read_dir(dir).unwrap() {
            let entry = entry.unwrap();
            if entry.path().is_dir() {
                walk(&entry.path(), files);
            } else {
                files.push(entry.path());
            }
        }
    }
    let mut files = Vec::new();
    walk(&fixtures(), &mut files);
    assert!(!files.is_empty());
    for path in files {
        let name = path.file_name().unwrap().to_string_lossy();
        assert!(!name.ends_with(".py") && !name.ends_with(".pyc"));
        let size = fs::metadata(&path).unwrap().len();
        assert!(
            size < 8 * 1024 * 1024,
            "{} is {size} bytes (limit 8 MiB)",
            path.display()
        );
    }
}
