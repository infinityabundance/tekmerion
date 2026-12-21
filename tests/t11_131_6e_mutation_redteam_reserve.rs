//! T11.131.6e integration tests: native Rust ports of the mutation harness,
//! sampled mutation driver and reserve-populations tooling.
//!
//! Fixtures under `tests/fixtures/t11_131_6e/` were recorded from the Python
//! prototypes before the port; these tests invoke only native Rust binaries
//! (plus the host `cpp`/`bash` needed by the committed sampled-mutation run
//! check) and run without a Python runtime. Write modes use temporary copies;
//! no protected path, sealed evidence, real spend, network or proof action is
//! touched. Timing fields in fast-search JSON are normalized before compare.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicU64, Ordering};

use tekmerion::tools::measurement_util::PValue;
use tekmerion::tools::mutation_harness;
use tekmerion::tools::py_json::{self, J};
use tekmerion::tools::reserve_populations;
use tekmerion::tools::sha256;

static COUNTER: AtomicU64 = AtomicU64::new(0);

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn fixtures() -> PathBuf {
    repo_root().join("tests/fixtures/t11_131_6e")
}

fn temp_dir(tag: &str) -> PathBuf {
    let path = std::env::temp_dir().join(format!(
        "tekmerion-t11-131-6e-{tag}-{}-{}",
        std::process::id(),
        COUNTER.fetch_add(1, Ordering::SeqCst)
    ));
    let _ = fs::remove_dir_all(&path);
    fs::create_dir_all(&path).unwrap();
    path
}

fn copy_dir(source: &Path, destination: &Path) {
    fs::create_dir_all(destination).unwrap();
    for entry in fs::read_dir(source).unwrap_or_else(|e| panic!("read {}: {e}", source.display())) {
        let entry = entry.unwrap();
        let target = destination.join(entry.file_name());
        if entry.path().is_dir() {
            copy_dir(&entry.path(), &target);
        } else {
            fs::copy(entry.path(), &target).unwrap();
        }
    }
}

fn fixture_text(rel: &str) -> String {
    let path = fixtures().join(rel);
    fs::read_to_string(&path).unwrap_or_else(|e| panic!("fixture {}: {e}", path.display()))
}

fn run_in(bin: &str, args: &[String], cwd: &Path, envs: &[(&str, &str)]) -> Output {
    let mut command = Command::new(bin);
    command.args(args).current_dir(cwd);
    for (key, value) in envs {
        command.env(key, value);
    }
    command
        .output()
        .unwrap_or_else(|error| panic!("running {bin}: {error}"))
}

fn stdout(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

fn parse_json(text: &str) -> J {
    py_json::parse(text, py_json::ParseOptions::relaxed()).expect("valid JSON")
}

fn strip_timing(value: &J) -> J {
    match value {
        J::Obj(members) => J::Obj(
            members
                .iter()
                .filter(|(key, _)| {
                    !matches!(
                        key.as_str(),
                        "elapsed_ms" | "detection_ms" | "total_ms" | "minimization_ms"
                    )
                })
                .map(|(key, value)| (key.clone(), strip_timing(value)))
                .collect(),
        ),
        J::Arr(items) => J::Arr(items.iter().map(strip_timing).collect()),
        other => other.clone(),
    }
}

fn pretty(value: &J) -> String {
    format!("{}\n", value.dumps_pretty(2, true, true))
}

fn mutation_common(root: &Path) -> Vec<String> {
    vec![
        "--manifest".into(),
        root.join("manifest.json").to_string_lossy().into_owned(),
        "--task".into(),
        "arm.demo.DEMO_CORRECT".into(),
        "--source".into(),
        root.join("source.S").to_string_lossy().into_owned(),
        "--object".into(),
        root.join("object.o").to_string_lossy().into_owned(),
        "--statement".into(),
        root.join("query.txt").to_string_lossy().into_owned(),
    ]
}

// ---------------------------------------------------------------------------
// mutation_harness
// ---------------------------------------------------------------------------

#[test]
fn mutation_harness_generate_fast_statements_and_refusals_match_fixtures() {
    let bin = env!("CARGO_BIN_EXE_mutation_harness");
    let root = fixtures().join("mutation_harness/root");
    let common = mutation_common(&root);
    let cwd = repo_root();

    // generate: exact stdout/stderr/rc.
    let mut args = vec!["generate".to_string()];
    args.extend(common.clone());
    let out = run_in(bin, &args, &cwd, &[]);
    assert_eq!(
        out.status.code(),
        Some(
            fixture_text("mutation_harness/expected/generate.rc")
                .trim()
                .parse()
                .unwrap()
        )
    );
    assert_eq!(
        stdout(&out),
        fixture_text("mutation_harness/expected/generate.out")
    );
    assert_eq!(
        stderr(&out),
        fixture_text("mutation_harness/expected/generate.err")
    );

    // fast: JSON equal after removing volatile timing fields.
    let mut args = vec!["fast".to_string(), "--random-cases".into(), "8".into()];
    args.extend(common.clone());
    let out = run_in(bin, &args, &cwd, &[]);
    assert_eq!(out.status.code(), Some(0), "{}", stderr(&out));
    assert_eq!(
        stderr(&out),
        fixture_text("mutation_harness/expected/fast.err")
    );
    let got = strip_timing(&parse_json(&stdout(&out)));
    let want = strip_timing(&parse_json(&fixture_text(
        "mutation_harness/expected/fast.out",
    )));
    assert_eq!(
        pretty(&got),
        pretty(&want),
        "fast JSON parity after timing normalization"
    );

    // statements: output paths under the temp out-dir normalized to <OUTDIR>.
    let tmp = temp_dir("mh-statements");
    let out_dir = tmp.join("out");
    let mut args = vec![
        "statements".to_string(),
        "--out-dir".into(),
        out_dir.to_string_lossy().into_owned(),
        "--binding-script".into(),
        "".into(),
    ];
    args.extend(common);
    let out = run_in(bin, &args, &cwd, &[]);
    assert_eq!(out.status.code(), Some(0), "{}", stderr(&out));
    assert_eq!(
        stderr(&out),
        fixture_text("mutation_harness/expected/statements.err")
    );
    let normalized = stdout(&out)
        .replace(&out_dir.to_string_lossy().into_owned(), "<OUTDIR>")
        .replace(
            &fs::canonicalize(&out_dir)
                .unwrap_or_else(|_| out_dir.clone())
                .to_string_lossy()
                .into_owned(),
            "<OUTDIR>",
        );
    assert_eq!(
        normalized,
        fixture_text("mutation_harness/expected/statements.out")
    );
    assert!(out_dir.join("S1.txt").is_file());
    assert!(out_dir.join("S2.txt").is_file());

    // malformed manifest refusal: exact stderr and exit code.
    let bad = root.join("bad.json");
    let args = vec![
        "generate".into(),
        "--manifest".into(),
        bad.to_string_lossy().into_owned(),
        "--task".into(),
        "arm.demo.DEMO_CORRECT".into(),
        "--source".into(),
        root.join("source.S").to_string_lossy().into_owned(),
        "--object".into(),
        root.join("object.o").to_string_lossy().into_owned(),
        "--statement".into(),
        root.join("query.txt").to_string_lossy().into_owned(),
    ];
    let out = run_in(bin, &args, &cwd, &[]);
    assert_eq!(
        out.status.code(),
        Some(
            fixture_text("mutation_harness/expected/bad_manifest.rc")
                .trim()
                .parse()
                .unwrap()
        )
    );
    assert_eq!(
        stderr(&out),
        fixture_text("mutation_harness/expected/bad_manifest.err")
    );
    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn mutation_harness_capture_evidence_classification_matches_fixture() {
    let fixture = parse_json(&fixture_text(
        "mutation_harness/expected/capture_evidence.json",
    ));
    let cases = fixture.as_arr().expect("array of cases");
    assert!(!cases.is_empty());
    for case in cases {
        let input = case.get("input").expect("input");
        let expected = case.get("output").expect("output");
        let rc = input.get("rc").and_then(J::as_i64).unwrap();
        let stdout_text = input.get("stdout").and_then(J::as_str).unwrap_or("");
        let stderr_text = input.get("stderr").and_then(J::as_str).unwrap_or("");
        let cap_fired = input.get("cap_fired").and_then(J::as_bool).unwrap();
        let got = mutation_harness::parse_capture_evidence(rc, stdout_text, stderr_text, cap_fired);
        assert_eq!(pretty(&got), pretty(expected));
    }
}

// ---------------------------------------------------------------------------
// sampled_mutation
// ---------------------------------------------------------------------------

#[test]
fn sampled_mutation_sample_fixture_and_bad_check() {
    let bin = env!("CARGO_BIN_EXE_sampled_mutation");
    let cwd = repo_root();
    let sample_fixture = fixtures().join("sampled_mutation/sample.json");
    let expected_sample = fs::read(&sample_fixture).unwrap();

    // `sample --check` against the recorded committed sample.
    let args = vec![
        "sample".into(),
        "--check".into(),
        sample_fixture.to_string_lossy().into_owned(),
    ];
    let out = run_in(bin, &args, &cwd, &[]);
    assert_eq!(out.status.code(), Some(0), "{}", stderr(&out));
    assert_eq!(
        stdout(&out),
        "sampled_mutation: sample check OK rows=48 population=246 strata=35\n"
    );

    // `sample` reproduces the committed bytes.
    let args = vec!["sample".to_string()];
    let out = run_in(bin, &args, &cwd, &[]);
    assert_eq!(out.status.code(), Some(0), "{}", stderr(&out));
    assert_eq!(out.stdout, expected_sample);

    // A wrong checked file fails with rc 1 and a FAILED stderr message.
    let tmp = temp_dir("sm-bad");
    let bad = tmp.join("sample.json");
    fs::write(&bad, b"{}\n").unwrap();
    let args = vec![
        "sample".into(),
        "--check".into(),
        bad.to_string_lossy().into_owned(),
    ];
    let out = run_in(bin, &args, &cwd, &[]);
    assert_eq!(out.status.code(), Some(1));
    assert!(stderr(&out).contains("sampled_mutation: sample check FAILED"));
    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn sampled_mutation_run_check_matches_committed_evidence() {
    // Bounded native run over the committed 48-row sample; requires only the
    // host assembler preprocessor and bash used by the committed binding script.
    if Command::new("cpp").arg("--version").output().is_err()
        || Command::new("bash").arg("--version").output().is_err()
    {
        return;
    }
    let bin = env!("CARGO_BIN_EXE_sampled_mutation");
    let cwd = repo_root();
    let tmp = temp_dir("sm-run");
    let args = vec![
        "run".into(),
        "--check".into(),
        "--out-dir".into(),
        "research/experiments/xcii772".into(),
        "--work-dir".into(),
        tmp.join("work").to_string_lossy().into_owned(),
    ];
    let out = run_in(bin, &args, &cwd, &[]);
    assert_eq!(out.status.code(), Some(0), "{}", stderr(&out));
    assert_eq!(
        stdout(&out),
        "sampled_mutation: run check OK sample=48 instruction=293/309 statement=96/96\n"
    );
    let _ = fs::remove_dir_all(&tmp);
}

// ---------------------------------------------------------------------------
// reserve_populations
// ---------------------------------------------------------------------------

#[test]
fn reserve_populations_fixture_write_check_select_and_refusals() {
    let bin = env!("CARGO_BIN_EXE_reserve_populations");
    let source_root = fixtures().join("reserve_populations/root");
    let expected = fixtures().join("reserve_populations/expected");
    let cwd = repo_root();
    let tmp = temp_dir("rp-write");
    copy_dir(&source_root, &tmp);

    let root_arg = tmp.to_string_lossy().into_owned();
    let out = run_in(
        bin,
        &["--root".into(), root_arg.clone(), "--write".into()],
        &cwd,
        &[],
    );
    assert_eq!(out.status.code(), Some(0), "{}", stderr(&out));
    assert_eq!(
        stdout(&out),
        fixture_text("reserve_populations/expected/write.out")
    );
    assert_eq!(
        stderr(&out),
        fixture_text("reserve_populations/expected/write.err")
    );
    let got_registry = fs::read(tmp.join("research/sealed/reserve-populations.json")).unwrap();
    let want_registry = fs::read(expected.join("registry.json")).unwrap();
    assert_eq!(sha256::hex(&got_registry), sha256::hex(&want_registry));

    let cases = [
        ("check", vec!["--check".to_string()]),
        ("select_a", vec!["--select".into(), "A".into()]),
        (
            "select_a_cap2",
            vec!["--select".into(), "A".into(), "--cap".into(), "2".into()],
        ),
        (
            "select_a_cap5",
            vec!["--select".into(), "A".into(), "--cap".into(), "5".into()],
        ),
        (
            "select_a_neg",
            vec!["--select".into(), "A".into(), "--cap".into(), "-1".into()],
        ),
        ("select_b_no_protocol", vec!["--select".into(), "B".into()]),
    ];
    for (name, extra) in cases {
        let mut args = vec!["--root".to_string(), root_arg.clone()];
        args.extend(extra);
        let out = run_in(bin, &args, &cwd, &[]);
        let rc: i32 = fixture_text(&format!("reserve_populations/expected/{name}.rc"))
            .trim()
            .parse()
            .unwrap();
        assert_eq!(
            out.status.code(),
            Some(rc),
            "{name}: stderr={}",
            stderr(&out)
        );
        assert_eq!(
            stdout(&out),
            fixture_text(&format!("reserve_populations/expected/{name}.out")),
            "{name} stdout"
        );
        assert_eq!(
            stderr(&out),
            fixture_text(&format!("reserve_populations/expected/{name}.err")),
            "{name} stderr"
        );
    }

    // Tampering with the registry is refused fail-closed.
    let registry_path = tmp.join("research/sealed/reserve-populations.json");
    let mut registry = parse_json(&fs::read_to_string(&registry_path).unwrap());
    let rows = registry.get_mut("rows").and_then(J::as_arr_mut).unwrap();
    let first = rows.first_mut().unwrap();
    first.insert("assigned_population", J::str("B"));
    fs::write(&registry_path, pretty(&registry)).unwrap();
    let out = run_in(
        bin,
        &["--root".into(), root_arg, "--check".into()],
        &cwd,
        &[],
    );
    assert_eq!(out.status.code(), Some(1));
    assert!(stderr(&out).contains("row assigned B missing from partition B"));
    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn reserve_populations_spent_ledger_analysis_matches_fixture() {
    let fixture = parse_json(&fixture_text(
        "reserve_populations/expected/spent_ledger_cases.json",
    ));
    for case in fixture.as_arr().expect("cases") {
        let input = case.get("input").expect("input");
        let expected = case.get("output").expect("output");
        let pv: PValue = input.to_pvalue().expect("pvalue");
        let got = reserve_populations::analyze_spent_ledger(&pv).expect("analysis");
        let got_text = format!("{}\n", got.dumps_pretty(2, true, true));
        assert_eq!(got_text, pretty(expected));
    }
}

#[test]
fn reserve_populations_committed_registries_and_v4_rederivation_match() {
    let bin = env!("CARGO_BIN_EXE_reserve_populations");
    let cwd = repo_root();
    let root_env = cwd.to_string_lossy().into_owned();
    let cases: Vec<(&str, Vec<String>)> = vec![
        ("real_check_v1", vec!["--check".into()]),
        (
            "real_check_v2",
            vec![
                "--check".into(),
                "--registry".into(),
                "research/sealed/reserve-populations-v2.json".into(),
            ],
        ),
        (
            "real_check_v3",
            vec![
                "--check".into(),
                "--registry".into(),
                "research/sealed/reserve-populations-v3.json".into(),
            ],
        ),
        (
            "real_check_v4",
            vec![
                "--check".into(),
                "--registry".into(),
                "research/sealed/reserve-populations-v4.json".into(),
            ],
        ),
        (
            "real_rederive_v4",
            vec!["--rederive-v4-report".into(), "-".into()],
        ),
    ];
    for (name, args) in cases {
        let out = run_in(bin, &args, &cwd, &[("TEKMERION_REPO_ROOT", &root_env)]);
        let rc: i32 = fixture_text(&format!("reserve_populations/expected/{name}.rc"))
            .trim()
            .parse()
            .unwrap();
        assert_eq!(out.status.code(), Some(rc), "{name}: {}", stderr(&out));
        assert_eq!(
            stdout(&out),
            fixture_text(&format!("reserve_populations/expected/{name}.out")),
            "{name} stdout"
        );
        assert_eq!(
            stderr(&out),
            fixture_text(&format!("reserve_populations/expected/{name}.err")),
            "{name} stderr"
        );
    }
}
