//! T11.131.2b integration tests for the native `tools/evidence_dimensions.py`
//! port and the closed reference-API/evidence-validator blockers.
//!
//! Every test runs without Python. Recorded parity fixtures under
//! `tests/fixtures/t11_131_2b/` were captured from the Python tools before this
//! port and are committed; the Rust implementations must match them byte-for-
//! byte except where a documented residual is explicitly normalised (timestamps,
//! source-tree identity, JSON/xz error message detail, and Python tracebacks).

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Mutex;

use tekmerion::tools::answer_self_containment;
use tekmerion::tools::claim;
use tekmerion::tools::claim_assessment;
use tekmerion::tools::current_evidence;
use tekmerion::tools::evidence_adjudication;
use tekmerion::tools::evidence_bound;
use tekmerion::tools::evidence_lifecycle;
use tekmerion::tools::evidence_util as eu;
use tekmerion::tools::json::{self, Json};
use tekmerion::tools::sha256;

const FIXTURES: &str = "tests/fixtures/t11_131_2b";

static BOUND_LOCK: Mutex<()> = Mutex::new(());

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn fixtures_dir() -> PathBuf {
    repo_root().join(FIXTURES)
}

fn fixture_text(rel: &str) -> String {
    fs::read_to_string(fixtures_dir().join(rel))
        .unwrap_or_else(|error| panic!("fixture {rel}: {error}"))
}

fn bin_path(name: &str) -> PathBuf {
    PathBuf::from(match name {
        "evidence_dimensions" => env!("CARGO_BIN_EXE_evidence_dimensions"),
        "tekmerion_api" => env!("CARGO_BIN_EXE_tekmerion_api"),
        "claim_assessment" => env!("CARGO_BIN_EXE_claim_assessment"),
        "claim_range_check" => env!("CARGO_BIN_EXE_claim_range_check"),
        "dependency_closure" => env!("CARGO_BIN_EXE_dependency_closure"),
        "bound_observation" => env!("CARGO_BIN_EXE_bound_observation"),
        "failure_store" => env!("CARGO_BIN_EXE_failure_store"),
        "re_adjudicate" => env!("CARGO_BIN_EXE_re_adjudicate"),
        other => panic!("unknown test binary {other}"),
    })
}

struct RunResult {
    code: i32,
    stdout: String,
    stderr: String,
}

fn run_bin(name: &str, args: &[&str]) -> RunResult {
    let mut command = Command::new(bin_path(name));
    command.current_dir(repo_root());
    command.args(args);
    let output = command.output().expect("spawn rust binary");
    RunResult {
        code: output.status.code().unwrap_or(-1),
        stdout: String::from_utf8_lossy(&output.stdout).into_owned(),
        stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
    }
}

fn read_fixture_result(prefix: &str) -> (i32, String, String) {
    let dir = fixtures_dir();
    let base = dir.join(prefix);
    let out = fs::read_to_string(base.with_extension("out")).unwrap_or_default();
    let err = fs::read_to_string(base.with_extension("err")).unwrap_or_default();
    let rc_text = fs::read_to_string(base.with_extension("rc")).unwrap_or_default();
    let rc = rc_text.trim().parse::<i32>().unwrap_or(-1);
    (rc, out, err)
}

fn normalize_current_source(text: &str) -> String {
    let mut result = String::new();
    let mut rest = text;
    while let Some(pos) = rest.find("current=") {
        result.push_str(&rest[..pos + "current=".len()]);
        let after = &rest[pos + "current=".len()..];
        if after.len() >= 64 && after.as_bytes()[..64].iter().all(u8::is_ascii_hexdigit) {
            result.push_str("<SOURCE>");
            rest = &after[64..];
        } else {
            rest = after;
        }
    }
    result.push_str(rest);
    result
}

fn normalize_emitter_binaries(text: &str) -> String {
    let mut lines: Vec<String> = Vec::new();
    for line in text.lines() {
        if line.starts_with("emitter_binary_sha256 ") {
            if let Some(eq) = line.find('=') {
                lines.push(format!("{}=<BIN>", &line[..eq]));
                continue;
            }
        }
        if line.starts_with("emitter_source_sha256 ") {
            lines.push("emitter_source_sha256 <SOURCE>".to_string());
            continue;
        }
        lines.push(line.to_string());
    }
    let mut joined = lines.join("\n");
    if text.ends_with('\n') {
        joined.push('\n');
    }
    joined
}

fn normalize_prefix_detail(text: &str, needle: &str) -> String {
    let mut out = Vec::new();
    for line in text.lines() {
        if let Some(index) = line.find(needle) {
            out.push(format!("{}{}<detail>", &line[..index], needle));
        } else {
            out.push(line.to_string());
        }
    }
    let mut joined = out.join("\n");
    if text.ends_with('\n') {
        joined.push('\n');
    }
    joined
}

fn target_dir(name: &str) -> PathBuf {
    repo_root().join("target/t11_131_2b").join(name)
}

fn clean_dir(path: &Path) {
    let _ = fs::remove_dir_all(path);
}

fn copy_dir(src: &Path, dst: &Path) {
    fs::create_dir_all(dst).unwrap();
    for entry in fs::read_dir(src).unwrap() {
        let entry = entry.unwrap();
        let from = entry.path();
        let to = dst.join(entry.file_name());
        if from.is_dir() {
            copy_dir(&from, &to);
        } else {
            fs::copy(&from, &to).unwrap();
        }
    }
}

// ---------------------------------------------------------------------------
// Major CLI modes recorded from Python
// ---------------------------------------------------------------------------

#[test]
fn cli_modes_match_recorded_python_outputs() {
    let cases: Vec<(&str, Vec<&str>, bool)> = vec![
        (
            "check_bundle",
            vec![
                "--check-bundle",
                "research/evidence/x86.bignum_madd",
                "research/evidence/x86.bignum_madd/MANIFEST.json",
            ],
            false,
        ),
        (
            "check_withholding",
            vec!["--check-withholding", "research/protocols/withholding.json"],
            false,
        ),
        (
            "check_emission",
            vec!["--check-emission", "research/axis-a/current-emission.csv"],
            true,
        ),
        (
            "check_admission",
            vec!["--check-admission", "research/axis-a/evidence-keys.csv"],
            false,
        ),
        (
            "check_dimensions",
            vec![
                "--check-dimensions",
                "research/axis-a/evidence-dimensions.csv",
            ],
            false,
        ),
        (
            "replay_events",
            vec![
                "--replay-events",
                "research/receipts/supersession-events.json",
            ],
            false,
        ),
        (
            "check_cr",
            vec![
                "--check-construction-record",
                "research/axis-a/construction-records/x86.bignum_cmadd.BIGNUM_CMADD_CORRECT.construction.json",
            ],
            false,
        ),
        (
            "admit_obs",
            vec![
                "--admit-observation",
                "research/axis-a/observations/x86__bignum_triple_p521__BIGNUM_TRIPLE_P521_CORRECT/observation.json",
            ],
            false,
        ),
        (
            "verify_auth_csv",
            vec![
                "--verify-authenticity",
                "research/axis-a/evidence-keys.csv",
            ],
            false,
        ),
        (
            "verify_auth_frozen",
            vec![
                "--verify-authenticity",
                "research/sealed/frozen.json",
                "--inventory-policy",
                "relative-to-recorded-inventory",
            ],
            false,
        ),
        (
            "verify_auth_frozen_req",
            vec![
                "--verify-authenticity",
                "research/sealed/frozen.json",
                "--require-inventory-policy",
            ],
            false,
        ),
    ];
    for (name, args, normalize_source) in cases {
        let result = run_bin("evidence_dimensions", &args);
        let (rc, out, err) = read_fixture_result(&format!("cli/{name}"));
        assert_eq!(result.code, rc, "{name}: {}", result.stdout);
        if normalize_source {
            assert_eq!(
                normalize_emitter_binaries(&normalize_current_source(&result.stdout)),
                normalize_emitter_binaries(&normalize_current_source(&out)),
                "{name} stdout"
            );
        } else {
            assert_eq!(result.stdout, out, "{name} stdout");
        }
        assert_eq!(result.stderr, err, "{name} stderr");
    }

    // --self-test: identical 96 lines in the same environment.
    let selftest = run_bin("evidence_dimensions", &["--self-test"]);
    let (rc, out, err) = read_fixture_result("cli/selftest");
    assert_eq!(selftest.code, rc, "selftest rc");
    assert_eq!(selftest.stderr, err, "selftest stderr");
    let actual_lines: Vec<&str> = selftest.stdout.lines().collect();
    let expected_lines: Vec<&str> = out.lines().collect();
    assert_eq!(
        actual_lines.len(),
        expected_lines.len(),
        "selftest line count"
    );
    if selftest.stdout != out {
        // If the environment can read the semantics model the 3 environment-
        // permission failures disappear; the structural lines must still match.
        assert!(
            selftest.stdout.contains("self-test ok")
                || selftest.stdout.contains("self-test FAILED: 3"),
            "unexpected selftest output:\n{}",
            selftest.stdout
        );
        let status_lines: Vec<&str> = expected_lines
            .iter()
            .copied()
            .filter(|line| !line.contains("self-test FAILED"))
            .collect();
        for line in status_lines {
            assert!(
                selftest.stdout.contains(line),
                "missing selftest line: {line}"
            );
        }
    }

    // Usage errors follow Python's SystemExit(str): message on stderr, rc 1.
    let unknown = run_bin("evidence_dimensions", &["--nope"]);
    assert_eq!(unknown.code, 1);
    assert!(unknown.stderr.contains("unknown argument '--nope'"));
    let missing = run_bin("evidence_dimensions", &["--check-bundle", "only-one-arg"]);
    assert_eq!(missing.code, 1);
    assert!(missing
        .stderr
        .contains("--check-bundle requires DIR and MANIFEST"));
}

#[test]
fn historical_generation_matches_recorded_python_outputs() {
    let work = target_dir("generation_test");
    clean_dir(&work);
    fs::create_dir_all(&work).unwrap();
    let out_csv = work.join("ed.csv");
    let keys_csv = work.join("keys.csv");
    let out_str = out_csv.to_string_lossy().into_owned();
    let keys_str = keys_csv.to_string_lossy().into_owned();
    let result = run_bin(
        "evidence_dimensions",
        &[
            "--historical-audit",
            "--out",
            &out_str,
            "--evidence-keys-out",
            &keys_str,
        ],
    );
    assert_eq!(result.code, 0, "stderr={}", result.stderr);
    let expected_stdout = fixture_text("generation_stdout.txt")
        .replace(".bench/t11_131_2b/ed.py.csv", "<ED>")
        .replace(".bench/t11_131_2b/keys.py.csv", "<KEYS>");
    let actual_stdout = result
        .stdout
        .replace(&format!("{out_str}"), "<ED>")
        .replace(&format!("{keys_str}"), "<KEYS>");
    assert_eq!(actual_stdout, expected_stdout);

    let expected_ed = normalize_current_source(&fixture_text("generation_ed.csv"));
    let actual_ed = normalize_current_source(&fs::read_to_string(&out_csv).unwrap());
    assert_eq!(actual_ed, expected_ed, "evidence-dimensions CSV");
    assert_eq!(
        fs::read_to_string(&keys_csv).unwrap(),
        fixture_text("generation_keys.csv"),
        "evidence-keys CSV"
    );
    clean_dir(&work);
}

#[test]
fn api_and_claim_assessment_match_recorded_fixtures() {
    let withholding = run_bin("tekmerion_api", &["--repo", ".", "withholding.status"]);
    assert_eq!(withholding.code, 0, "stderr={}", withholding.stderr);
    assert_eq!(
        withholding.stdout,
        fixture_text("api/api_withholding_status.json")
    );

    let x86 = run_bin(
        "tekmerion_api",
        &[
            "--repo",
            ".",
            "claim.assess",
            "--claim",
            "research/assessments/claims/x86-bignum-madd-checked.claim.json",
        ],
    );
    assert_eq!(x86.code, 1, "stderr={}", x86.stderr);
    assert_eq!(x86.stdout, fixture_text("api/api_claim_assess_x86.json"));

    let variant = run_bin(
        "tekmerion_api",
        &[
            "--repo",
            ".",
            "claim.assess",
            "--claim",
            "research/assessments/claims/variant-a-generalises.claim.json",
        ],
    );
    assert_eq!(variant.code, 1, "stderr={}", variant.stderr);
    assert_eq!(
        variant.stdout,
        fixture_text("api/api_claim_assess_variant.json")
    );

    for (claim_path, fixture_name) in [
        (
            "research/assessments/claims/x86-bignum-madd-checked.claim.json",
            "api/claim_assessment_x86.json",
        ),
        (
            "research/assessments/claims/variant-a-generalises.claim.json",
            "api/claim_assessment_variant.json",
        ),
    ] {
        let result = run_bin(
            "claim_assessment",
            &["--repo", ".", "--claim", claim_path, "--json"],
        );
        assert_eq!(result.code, 1, "stderr={}", result.stderr);
        assert_eq!(result.stdout, fixture_text(fixture_name), "{claim_path}");
    }
    let self_test = run_bin("claim_assessment", &["--self-test"]);
    assert_eq!(self_test.code, 0);
    assert!(self_test
        .stdout
        .contains("claim_assessment self-test ok: 4 cases"));

    // All seven claim kinds are declared full native; none remain blocked.
    for kind in claim::KINDS {
        assert!(
            claim::NATIVE_FULL_KINDS.contains(kind),
            "claim kind {kind} is not native full"
        );
    }
    assert!(claim::PORTING_BLOCKED_KINDS.is_empty());
    assert!(claim::NATIVE_PARTIAL_KINDS.is_empty());
    assert!(claim_assessment::DEFERRED_KINDS.is_empty());
}

// ---------------------------------------------------------------------------
// Bound observation build + admission
// ---------------------------------------------------------------------------

fn bound_args() -> Vec<String> {
    [
        "--task",
        "arm.bignum_add.BIGNUM_ADD_CORRECT",
        "--capture-workdir",
        "tests/fixtures/t11_131_2b/bound/capture",
        "--capture-log",
        "tests/fixtures/t11_131_2b/bound/capture.log",
        "--observation-dir",
        "target/t11_131_2b/bound_obs",
        "--adjudicator",
        "tests/fixtures/t11_131_2b/bound/adjudicate",
        "--object",
        "tests/fixtures/t11_131_2b/bound/capture/obj.o",
        "--statement",
        "tests/fixtures/t11_131_2b/bound/source/statement.txt",
        "--answer",
        "tests/fixtures/t11_131_2b/bound/source/answer.fed",
        "--exposure",
        "development-exposed",
        "--exposure-record",
        "research/axis-a/construction-exposure.json",
        "--hol-dir",
        "tests/fixtures/t11_131_2b/bound/hol",
        "--library-dir",
        "tests/fixtures/t11_131_2b/bound/lib",
        "--semantics-root",
        "target/t11_131_2b/bound_semantics",
        "--target-manifest",
        "research/sealed/targets.json",
        "--frozen",
        "tests/fixtures/t11_131_2b/bound/frozen.json",
        "--record-name",
        "bound-observation.json",
        "--also-observation-json",
    ]
    .iter()
    .map(|s| s.to_string())
    .collect()
}

fn ensure_bound_semantics() {
    let path = repo_root().join("target/t11_131_2b/bound_semantics/arm/proofs/base.ml");
    if !path.is_file() {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(
            &path,
            fs::read(fixtures_dir().join("bound/semantics_model.txt")).unwrap(),
        )
        .unwrap();
    }
}

fn build_bound_unlocked() -> RunResult {
    ensure_bound_semantics();
    let args = bound_args();
    let refs: Vec<&str> = args.iter().map(String::as_str).collect();
    run_bin("bound_observation", &refs)
}

fn ensure_bound_obs_unlocked() {
    if !repo_root()
        .join("target/t11_131_2b/bound_obs/observation.json")
        .is_file()
    {
        let result = build_bound_unlocked();
        assert_eq!(result.code, 0, "bound build failed: {}", result.stderr);
    }
}

fn normalized_record(value: &mut Json) {
    if let Some(map) = value.as_obj_mut() {
        map.remove("adjudicated_at_utc");
        if let Some(Json::Obj(reconstruction)) = map.get_mut("reconstruction") {
            reconstruction.remove("built_at_utc");
            reconstruction.remove("captured_at_utc");
        }
    }
}

#[test]
fn bound_observation_build_matches_recorded_python_fixture() {
    let _guard = BOUND_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    clean_dir(&target_dir("bound_obs"));
    let result = build_bound_unlocked();
    assert_eq!(result.code, 0, "stderr={}", result.stderr);
    assert_eq!(result.stdout, fixture_text("bound_stdout.txt"));

    let record_path = target_dir("bound_obs/bound-observation.json");
    let observation_path = target_dir("bound_obs/observation.json");
    let record_bytes = fs::read(&record_path).unwrap();
    assert_eq!(record_bytes, fs::read(&observation_path).unwrap());
    let mut actual = json::parse_exact(&record_bytes).unwrap();
    let mut expected =
        json::parse_exact(&fs::read(fixtures_dir().join("bound/expected_record.json")).unwrap())
            .unwrap();
    normalized_record(&mut actual);
    normalized_record(&mut expected);
    assert_eq!(actual, expected);

    assert_eq!(
        fs::read(target_dir("bound_obs/statement.txt")).unwrap(),
        fs::read(fixtures_dir().join("bound/source/statement.txt")).unwrap()
    );
    assert_eq!(
        fs::read(target_dir("bound_obs/answer.fed")).unwrap(),
        fs::read(fixtures_dir().join("bound/source/answer.fed")).unwrap()
    );
    assert!(target_dir("bound_obs/capture.log.gz").is_file());
    let restored =
        eu::gzip_decompress(&fs::read(target_dir("bound_obs/capture.log.gz")).unwrap()).unwrap();
    assert_eq!(
        sha256::hex(&restored),
        expected
            .get("transcript")
            .and_then(|t| t.get_str("sha256"))
            .unwrap_or("")
    );

    // The rebuilt record is admitted by the native admission path.
    let observation = observation_path.to_string_lossy().into_owned();
    let admission = run_bin(
        "evidence_dimensions",
        &["--admit-observation", &observation],
    );
    assert_eq!(admission.code, 0, "{}", admission.stdout);
    assert!(admission
        .stdout
        .starts_with("bound_observation arm.bignum_add.BIGNUM_ADD_CORRECT"));
    assert!(admission.stdout.contains("  K_proof "));
    assert!(admission.stdout.ends_with("admitted 1\n"));

    // Exposure is validated like Python argparse choices.
    let args = bound_args();
    let refs: Vec<&str> = args
        .iter()
        .map(|value| {
            if value == "development-exposed" {
                "bogus"
            } else {
                value.as_str()
            }
        })
        .collect();
    let bad = run_bin("bound_observation", &refs);
    assert_eq!(bad.code, 2);
    assert!(bad.stderr.contains("--exposure"));

    // A manifest task mismatch is refused (rc 1) before a record is written.
    let capture = target_dir("bound_bad_capture");
    clean_dir(&capture);
    fs::create_dir_all(&capture).unwrap();
    fs::write(capture.join("manifest.txt"), "task=arm.other.T\narch=arm\n").unwrap();
    fs::write(capture.join("capture.log"), "log\n").unwrap();
    let obs = target_dir("bound_bad_obs");
    clean_dir(&obs);
    let bad_capture = capture.to_string_lossy().into_owned();
    let bad_log = capture.join("capture.log").to_string_lossy().into_owned();
    let bad_obs = obs.to_string_lossy().into_owned();
    let mismatch = run_bin(
        "bound_observation",
        &[
            "--task",
            "arm.bignum_add.BIGNUM_ADD_CORRECT",
            "--capture-workdir",
            &bad_capture,
            "--capture-log",
            &bad_log,
            "--observation-dir",
            &bad_obs,
            "--adjudicator",
            "tests/fixtures/t11_131_2b/bound/adjudicate",
            "--object",
            "tests/fixtures/t11_131_2b/bound/capture/obj.o",
            "--statement",
            "tests/fixtures/t11_131_2b/bound/source/statement.txt",
            "--answer",
            "tests/fixtures/t11_131_2b/bound/source/answer.fed",
            "--exposure",
            "unknown",
        ],
    );
    assert_eq!(mismatch.code, 1);
    assert!(mismatch.stderr.contains("manifest task"));
    assert!(!obs.join("bound-observation.json").exists());
    clean_dir(&capture);
    clean_dir(&obs);
}

#[test]
fn bound_observation_negative_records_match_recorded_python_outputs() {
    let _guard = BOUND_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    ensure_bound_obs_unlocked();
    let target = repo_root().join("target/t11_131_2b/neg");
    fs::create_dir_all(&target).unwrap();
    let cases = [
        "admit_schema",
        "admit_artifact_sha",
        "admit_certificate_sha",
        "admit_transcript_sha",
        "admit_key_mismatch",
        "admit_adjudication_missing",
        "admit_invalid",
    ];
    for case in cases {
        let src = fixtures_dir().join("neg").join(format!("{case}.json"));
        let dst = target.join(format!("{case}.json"));
        fs::copy(&src, &dst).unwrap();
        let rel = format!("target/t11_131_2b/neg/{case}.json");
        let result = run_bin("evidence_dimensions", &["--admit-observation", &rel]);
        let (rc, out, _err) = read_fixture_result(&format!("neg_expected/{case}"));
        assert_eq!(result.code, rc, "{case}: {}", result.stdout);
        if case == "admit_invalid" {
            assert!(result
                .stdout
                .contains(&format!("  refuse {rel}: unreadable: ")));
        } else {
            assert_eq!(result.stdout, out, "{case}");
        }
    }
}

// ---------------------------------------------------------------------------
// Bundle / withholding / construction / lifecycle / policy validators
// ---------------------------------------------------------------------------

#[test]
fn bundle_validation_parity_and_edge_cases() {
    let (rc, out, err) = read_fixture_result("neg_expected/bundle_valid");
    let valid = run_bin(
        "evidence_dimensions",
        &[
            "--check-bundle",
            "tests/fixtures/t11_131_2b/bundle",
            "tests/fixtures/t11_131_2b/bundle/MANIFEST.json",
        ],
    );
    assert_eq!(valid.code, rc);
    assert_eq!(valid.stdout, out);
    assert_eq!(valid.stderr, err);
    assert!(valid.stdout.contains("admitted 1"));

    let target = repo_root().join("target/t11_131_2b/neg");
    fs::create_dir_all(&target).unwrap();
    let cases = [
        "bundle_missing_role",
        "bundle_missing_role_entry",
        "bundle_member_sha",
        "bundle_bytes_mismatch",
        "bundle_xz_digest",
        "bundle_path_escape",
        "bundle_badjson",
        "bundle_xz_corrupt",
    ];
    for case in cases {
        let dst = target.join(case);
        copy_dir(&fixtures_dir().join("neg").join(case), &dst);
        let dir_rel = format!("target/t11_131_2b/neg/{case}");
        let manifest_rel = format!("{dir_rel}/MANIFEST.json");
        let result = run_bin(
            "evidence_dimensions",
            &["--check-bundle", &dir_rel, &manifest_rel],
        );
        let (expected_rc, expected_out, _err) =
            read_fixture_result(&format!("neg_expected/{case}"));
        assert_eq!(result.code, expected_rc, "{case}: {}", result.stdout);
        let actual = if case == "bundle_badjson" {
            normalize_prefix_detail(&result.stdout, "evidence-bundle-manifest-invalid-json:")
        } else if case == "bundle_xz_corrupt" {
            normalize_prefix_detail(&result.stdout, "evidence-bundle-transcript-not-xz:")
        } else {
            result.stdout.clone()
        };
        let expected = if case == "bundle_badjson" {
            normalize_prefix_detail(&expected_out, "evidence-bundle-manifest-invalid-json:")
        } else if case == "bundle_xz_corrupt" {
            normalize_prefix_detail(&expected_out, "evidence-bundle-transcript-not-xz:")
        } else {
            expected_out.clone()
        };
        assert_eq!(actual, expected, "{case}");
    }
    // Missing directory: exact parity with recorded Python output.
    let missing = run_bin(
        "evidence_dimensions",
        &[
            "--check-bundle",
            "target/t11_131_2b/neg/bundle_missing_dir",
            "target/t11_131_2b/neg/bundle_missing_dir/MANIFEST.json",
        ],
    );
    let (rc, out, err) = read_fixture_result("neg_expected/bundle_missing_dir");
    assert_eq!(
        (missing.code, missing.stdout, missing.stderr),
        (rc, out, err)
    );

    // Symlink escaping the bundle root is refused as a path escape.
    let escape = target.join("bundle_symlink_escape");
    copy_dir(&fixtures_dir().join("neg/bundle_member_sha"), &escape);
    // restore a clean base copy
    clean_dir(&escape);
    copy_dir(&fixtures_dir().join("bundle"), &escape);
    let outside = target.join("outside.txt");
    fs::write(&outside, b"outside\n").unwrap();
    std::os::unix::fs::symlink(&outside, escape.join("escape.link")).unwrap();
    let mut manifest = json::parse_exact(&fs::read(escape.join("MANIFEST.json")).unwrap()).unwrap();
    if let Some(files) = manifest.get_mut("files").and_then(Json::as_array_mut) {
        files.push(Json::object([
            ("name", Json::Str("escape.link".into())),
            ("sha256", Json::Str("0".repeat(64))),
            ("bytes", Json::Int(0)),
        ]));
    }
    fs::write(
        escape.join("MANIFEST.json"),
        format!("{}\n", json::encode_pretty(&manifest, 1)),
    )
    .unwrap();
    let escape_rel = "target/t11_131_2b/neg/bundle_symlink_escape";
    let link_result = run_bin(
        "evidence_dimensions",
        &[
            "--check-bundle",
            escape_rel,
            &format!("{escape_rel}/MANIFEST.json"),
        ],
    );
    assert_eq!(link_result.code, 1);
    assert!(link_result
        .stdout
        .contains("evidence-bundle-path-escape:escape.link"));
}

#[test]
fn withholding_construction_lifecycle_and_policy_negatives() {
    let target = repo_root().join("target/t11_131_2b/neg");
    fs::create_dir_all(&target).unwrap();

    // Withholding negative fixtures.
    for case in [
        "withholding_protocol_mismatch",
        "withholding_records_missing",
        "withholding_not_verified",
        "withholding_receipt_mismatch",
        "withholding_withheld_empty",
        "withholding_version_mismatch",
    ] {
        let src = fixtures_dir().join("neg").join(format!("{case}.json"));
        let dst = target.join(format!("{case}.json"));
        fs::copy(&src, &dst).unwrap();
        let rel = format!("target/t11_131_2b/neg/{case}.json");
        let result = run_bin("evidence_dimensions", &["--check-withholding", &rel]);
        let (rc, out, err) = read_fixture_result(&format!("neg_expected/{case}"));
        assert_eq!(
            (result.code, result.stdout, result.stderr),
            (rc, out, err),
            "{case}"
        );
    }
    // Invalid JSON is a structured refusal (Python exits 1 with a traceback).
    let invalid_w = fixtures_dir().join("neg/withholding_invalid.json");
    fs::copy(&invalid_w, target.join("withholding_invalid.json")).unwrap();
    let rel = "target/t11_131_2b/neg/withholding_invalid.json";
    let result = run_bin("evidence_dimensions", &["--check-withholding", rel]);
    assert_eq!(result.code, 1);
    assert!(result
        .stdout
        .contains(&format!("withholding protocol not found: {rel}")));
    let missing = run_bin(
        "evidence_dimensions",
        &["--check-withholding", "target/t11_131_2b/neg/missing.json"],
    );
    assert_eq!(missing.code, 1);
    assert!(missing.stdout.contains("withholding protocol not found"));

    // Construction record negative fixtures.
    for case in [
        "construction_evidence_digest",
        "construction_evidence_missing",
        "construction_schema",
        "construction_sealed_status",
        "construction_task_missing",
        "construction_invalid",
    ] {
        let src = fixtures_dir().join("neg").join(format!("{case}.json"));
        let dst = target.join(format!("{case}.json"));
        fs::copy(&src, &dst).unwrap();
        let rel = format!("target/t11_131_2b/neg/{case}.json");
        let result = run_bin(
            "evidence_dimensions",
            &["--check-construction-record", &rel],
        );
        let (rc, out, _err) = read_fixture_result(&format!("neg_expected/{case}"));
        assert_eq!(result.code, rc, "{case}: {}", result.stdout);
        if case == "construction_invalid" {
            assert_eq!(
                normalize_prefix_detail(&result.stdout, "  refuse invalid-json:"),
                normalize_prefix_detail(&out, "  refuse invalid-json:")
            );
        } else {
            assert_eq!(result.stdout, out, "{case}");
        }
    }
    let missing_cr = run_bin(
        "evidence_dimensions",
        &[
            "--check-construction-record",
            "target/t11_131_2b/neg/missing.json",
        ],
    );
    assert_eq!(missing_cr.code, 2);
    assert!(missing_cr.stdout.contains("  refuse unreadable: "));

    // Recompute refuses before writing when the verdict/answer is absent.
    let no_verdict = run_bin(
        "evidence_dimensions",
        &[
            "--recompute-construction-record",
            "target/t11_131_2b/neg/construction_task_missing.json",
            "--answer",
            "tests/fixtures/t11_131_2b/bound/source/answer.fed",
        ],
    );
    assert_eq!(no_verdict.code, 2);
    assert!(no_verdict
        .stderr
        .contains("--recompute-construction-record requires --verdict FILE"));
    let no_answer = run_bin(
        "evidence_dimensions",
        &[
            "--recompute-construction-record",
            "target/t11_131_2b/neg/construction_task_missing.json",
            "--verdict",
            "tests/fixtures/t11_131_2b/bound/capture.log",
        ],
    );
    assert_eq!(no_answer.code, 2);
    assert!(no_answer
        .stderr
        .contains("--recompute-construction-record requires --answer FILE"));

    // Lifecycle replay negative fixtures.
    for case in ["events_unknown_event", "events_empty_events"] {
        let src = fixtures_dir().join("neg").join(format!("{case}.json"));
        let dst = target.join(format!("{case}.json"));
        fs::copy(&src, &dst).unwrap();
        let rel = format!("target/t11_131_2b/neg/{case}.json");
        let result = run_bin("evidence_dimensions", &["--replay-events", &rel]);
        let (rc, out, err) = read_fixture_result(&format!("neg_expected/{case}"));
        assert_eq!(
            (result.code, result.stdout, result.stderr),
            (rc, out, err),
            "{case}"
        );
    }
    fs::copy(
        fixtures_dir().join("neg/events_invalid.json"),
        target.join("events_invalid.json"),
    )
    .unwrap();
    let invalid_events = run_bin(
        "evidence_dimensions",
        &[
            "--replay-events",
            "target/t11_131_2b/neg/events_invalid.json",
        ],
    );
    assert_eq!(invalid_events.code, 1);
    assert!(invalid_events
        .stdout
        .contains("lifecycle events not found: target/t11_131_2b/neg/events_invalid.json"));

    // Policy preservation refusal on a mutated dimensions table.
    fs::copy(
        fixtures_dir().join("neg/dims_mutated.csv"),
        target.join("dims_mutated.csv"),
    )
    .unwrap();
    let policy = run_bin(
        "evidence_dimensions",
        &[
            "--check-dimensions",
            "target/t11_131_2b/neg/dims_mutated.csv",
        ],
    );
    let (rc, out, err) = read_fixture_result("neg_expected/policy_mutated");
    assert_eq!((policy.code, policy.stdout, policy.stderr), (rc, out, err));
}

// ---------------------------------------------------------------------------
// Dependency-closure substitution control
// ---------------------------------------------------------------------------

fn normalize_tampered_path(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(pos) = rest.find("/tmp/tekmerion-substitution-control/") {
        out.push_str(&rest[..pos]);
        let after = &rest[pos..];
        let end = after.find("/observation.json");
        match end {
            Some(index) => {
                out.push_str("<TAMPERED>");
                rest = &after[index + "/observation.json".len()..];
            }
            None => {
                out.push_str(after);
                rest = "";
            }
        }
    }
    out.push_str(rest);
    out
}

#[test]
fn dependency_closure_substitution_control_parity() {
    let _guard = BOUND_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    ensure_bound_obs_unlocked();
    let obs_store = target_dir("sub_obs/arm__bignum_add__BIGNUM_ADD_CORRECT");
    let _ = fs::remove_dir_all(obs_store.parent().unwrap());
    fs::create_dir_all(&obs_store).unwrap();
    fs::copy(
        target_dir("bound_obs/observation.json"),
        obs_store.join("observation.json"),
    )
    .unwrap();
    let result = run_bin(
        "dependency_closure",
        &[
            "--substitution-control",
            "arm.bignum_add.BIGNUM_ADD_CORRECT",
            "--dimensions",
            "tests/fixtures/t11_131_2b/sub_dims.csv",
            "--keys",
            "tests/fixtures/t11_131_2b/sub_keys.csv",
            "--observations",
            "target/t11_131_2b/sub_obs",
        ],
    );
    assert_eq!(result.code, 0, "stderr={}", result.stderr);
    assert_eq!(
        normalize_tampered_path(&result.stdout),
        fixture_text("substitution_control.out")
    );
    assert!(result
        .stdout
        .contains("substitution_control accepted=false"));
    assert!(result
        .stdout
        .contains("adjudication:answer_sha256-mismatch"));
    assert!(result.stdout.contains("baseline admitted 1"));

    // Missing bound observation is refused before any tampered copy is written.
    let missing = run_bin(
        "dependency_closure",
        &[
            "--substitution-control",
            "arm.bignum_add.BIGNUM_ADD_CORRECT",
            "--dimensions",
            "tests/fixtures/t11_131_2b/sub_dims.csv",
            "--keys",
            "tests/fixtures/t11_131_2b/sub_keys.csv",
            "--observations",
            "target/t11_131_2b/sub_obs_missing",
        ],
    );
    assert_eq!(missing.code, 2);
    assert!(missing
        .stdout
        .contains("has no validated bound observation"));
    clean_dir(&target_dir("sub_obs"));
}

// ---------------------------------------------------------------------------
// claim_range_check default native checker
// ---------------------------------------------------------------------------

fn git(cwd: &Path, args: &[&str], envs: &[(&str, &str)]) -> String {
    let mut command = Command::new("git");
    command.current_dir(cwd);
    command.args(args);
    for (key, value) in envs {
        command.env(key, value);
    }
    let output = command.output().expect("spawn git");
    assert!(
        output.status.success(),
        "git {args:?} failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8_lossy(&output.stdout).into_owned()
}

#[test]
fn claim_range_check_native_default_matches_python_fixtures() {
    // Fixed historical range in the real repository (immutable commits).
    let real = run_bin(
        "claim_range_check",
        &[
            "--repo",
            ".",
            "--base",
            "62e77b6afbf58e64d300dcdb570d1b87438ca67e",
            "--head",
            "51ba8d2214bd08e76286ca2ade67b74ec37edcc1",
        ],
    );
    let (rc, out, err) = read_fixture_result("claim_range_real");
    assert_eq!(
        (real.code, real.stdout.as_str(), real.stderr.as_str()),
        (rc, out.as_str(), err.as_str())
    );

    // Deterministic temporary repository: one pass, one refused claim.
    let repo = target_dir("cr_repo");
    clean_dir(&repo);
    fs::create_dir_all(&repo).unwrap();
    git(&repo, &["init", "-q", "--template="], &[]);
    git(&repo, &["config", "user.name", "Fixture"], &[]);
    git(
        &repo,
        &["config", "user.email", "fixture@example.invalid"],
        &[],
    );
    let commits = [
        (
            "hello\n",
            "T11.1: add fixture note",
            "2024-01-01T00:00:00+0000",
        ),
        (
            "world\n",
            "T11.2: verify proof for BIGNUM_ADD_CORRECT",
            "2024-01-02T00:00:00+0000",
        ),
        (
            "world2\n",
            "T11.3: BIGNUM_ADD_CORRECT proved",
            "2024-01-03T00:00:00+0000",
        ),
    ];
    for (content, message, date) in commits {
        fs::write(repo.join("note.txt"), content).unwrap();
        git(&repo, &["add", "note.txt"], &[]);
        git(
            &repo,
            &["commit", "-q", "--no-verify", "-m", message],
            &[("GIT_AUTHOR_DATE", date), ("GIT_COMMITTER_DATE", date)],
        );
    }
    let base = git(&repo, &["rev-list", "--max-parents=0", "HEAD"], &[])
        .trim()
        .to_string();
    let head = git(&repo, &["rev-parse", "HEAD"], &[]).trim().to_string();
    assert_eq!(base, "8ccb2f8d48d212a8868241ee674240e4ee6bb44f");
    assert_eq!(head, "976cb2254d04ac95343f7d394c24df4e58952f56");
    let repo_str = repo.to_string_lossy().into_owned();
    let result = run_bin(
        "claim_range_check",
        &["--repo", &repo_str, "--base", &base, "--head", &head],
    );
    let (rc, out, err) = read_fixture_result("claim_range_refused");
    assert_eq!(
        (result.code, result.stdout.as_str(), result.stderr.as_str()),
        (rc, out.as_str(), err.as_str())
    );

    // Explicit Python checker is still refused; missing checker is refused.
    let py_checker = run_bin(
        "claim_range_check",
        &[
            "--repo",
            &repo_str,
            "--base",
            &base,
            "--head",
            &head,
            "--checker",
            "tools/commit_subject_check.py",
        ],
    );
    assert_eq!(py_checker.code, 2);
    assert!(py_checker
        .stderr
        .contains("refusing to invoke a Python checker"));
    let missing_checker = run_bin(
        "claim_range_check",
        &[
            "--repo",
            &repo_str,
            "--base",
            &base,
            "--head",
            &head,
            "--checker",
            "target/t11_131_2b/no-such-checker",
        ],
    );
    assert_eq!(missing_checker.code, 2);
    assert!(missing_checker.stderr.contains("checker not found"));
    clean_dir(&repo);
}

// ---------------------------------------------------------------------------
// failure_store seed-real
// ---------------------------------------------------------------------------

// The committed failure store predates the T11.134.5 repository-state
// correction appended to research/receipts/xcii455-modular-close.md. Fresh
// `seed-real` computes the current-content addresses for the two n25519 events,
// their two diagnoses and their refines link; the committed content-addressed
// records are preserved unchanged. The erratum
// (research/receipts/xcii455-provenance-erratum.md, asserted in
// tests/t11_131_8e_batch/failure_store.rs) records the exact before/after
// addresses. Compare the seeded tree against the committed tree with exactly
// that documented remapping and receipt-digest normalisation, and byte-for-byte
// equality for every other record.
const XCII455_OLD_RECEIPT_SHA: &str =
    "98ce8c9de3f214a83d47eb5f8a87fe3fb78680e370b5531b7ae1754e9d9ef549";
const XCII455_NEW_RECEIPT_SHA: &str =
    "518a05a797ff988ec3e10a0d6b080a7e4d1f607fce8869bd4db6c098fef89c71";
const XCII455_ADDRESS_MAP: [(&str, &str); 5] = [
    (
        "90ad1a7542b5945615b037707bbd3544c135fa9aaae92fb98eb56fe49710f24d",
        "9faf404b6d7c1ca318432ab50160e0362cb66e1463feffe7bb94d4ca5a679f43",
    ),
    (
        "fec891158671822410fc3e29a3e5264b8d6dd870a72e42ff2a22da74e4aaad69",
        "78bff674fbe4bf07c87a6c68eac050c57cdb72bad621e47cda2072746281c99a",
    ),
    (
        "127e234e343928f97fbd1deee5ff664d44828fe3bfef9da09bb82b1ee9f3a3a1",
        "b7f4ec3b5d75d085b7c30fb51a6f04603417c0bd7127127f2e45dea20461c4a6",
    ),
    (
        "1491a2401b4c67e33bbd19647c264ec1803ef4615348ba44953744dfccd15a22",
        "a9fa06f87bddd26021e1f5808393cdad5402c05fb69730b8a5ec97b7f6befec2",
    ),
    (
        "30ec9f0f20d3a4e2666514e67182785301c19aa95b0a04988e95db5609cc6240",
        "9e3652c23a6e12e6b01c352ee914d6527ee14576ddc0787f863fad20663afbef",
    ),
];

fn replace_json_strings(value: &mut Json, from: &str, to: &str) {
    match value {
        Json::Str(text) => {
            if text == from {
                *text = to.to_string();
            }
        }
        Json::Arr(items) => {
            for item in items {
                replace_json_strings(item, from, to);
            }
        }
        Json::Obj(members) => {
            for item in members.values_mut() {
                replace_json_strings(item, from, to);
            }
        }
        _ => {}
    }
}

fn sort_object_arrays(value: &mut Json) {
    match value {
        Json::Arr(items) => {
            for item in items.iter_mut() {
                sort_object_arrays(item);
            }
            if items.len() > 1 && items.iter().all(|item| matches!(item, Json::Obj(_))) {
                items.sort_by_key(json::encode_canonical);
            }
        }
        Json::Obj(members) => {
            for item in members.values_mut() {
                sort_object_arrays(item);
            }
        }
        _ => {}
    }
}

fn collect_seed_files(root: &Path, prefix: &str, out: &mut Vec<String>) {
    for entry in fs::read_dir(root).unwrap() {
        let entry = entry.unwrap();
        let name = entry.file_name().to_string_lossy().into_owned();
        let rel = if prefix.is_empty() {
            name
        } else {
            format!("{prefix}/{name}")
        };
        if entry.path().is_dir() {
            collect_seed_files(&entry.path(), &rel, out);
        } else {
            out.push(rel);
        }
    }
}

fn mapped_seed_path(rel: &str) -> String {
    let mut mapped = rel.to_string();
    for (old, new) in XCII455_ADDRESS_MAP {
        mapped = mapped.replace(old, new);
    }
    mapped
}

fn compare_seed_json(left_path: &Path, right_path: &Path) {
    let mut left = json::parse_exact(&fs::read(left_path).unwrap()).unwrap();
    let mut right = json::parse_exact(&fs::read(right_path).unwrap()).unwrap();
    for (old, new) in XCII455_ADDRESS_MAP {
        replace_json_strings(&mut left, old, new);
    }
    replace_json_strings(
        &mut left,
        XCII455_OLD_RECEIPT_SHA,
        "<documented-receipt-digest>",
    );
    replace_json_strings(
        &mut right,
        XCII455_NEW_RECEIPT_SHA,
        "<documented-receipt-digest>",
    );
    sort_object_arrays(&mut left);
    sort_object_arrays(&mut right);
    assert_eq!(
        json::encode_canonical(&left),
        json::encode_canonical(&right),
        "seed-real record differs outside the documented xcii455 erratum: {} vs {}",
        left_path.display(),
        right_path.display()
    );
}

fn compare_committed_seed_tree(committed: &Path, generated: &Path) {
    let mut committed_files = Vec::new();
    let mut generated_files = Vec::new();
    collect_seed_files(committed, "", &mut committed_files);
    collect_seed_files(generated, "", &mut generated_files);
    committed_files.sort();
    generated_files.sort();
    let mut expected_generated: Vec<String> = committed_files
        .iter()
        .map(|rel| mapped_seed_path(rel))
        .collect();
    expected_generated.sort();
    assert_eq!(
        expected_generated, generated_files,
        "the seeded store must match the committed store under the documented xcii455 address remapping"
    );
    for rel in &committed_files {
        let mapped = mapped_seed_path(rel);
        compare_seed_json(&committed.join(rel), &generated.join(&mapped));
    }
}

#[test]
fn failure_store_seed_real_matches_python_and_committed_store() {
    let root_rel = "target/t11_131_2b/fs_seed_parity";
    let root = repo_root().join(root_rel);
    clean_dir(&root);
    fs::create_dir_all(&root).unwrap();
    let first = run_bin("failure_store", &["--root", root_rel, "seed-real"]);
    assert_eq!(first.code, 0, "stderr={}", first.stderr);
    assert_eq!(first.stdout, fixture_text("seed_real.out"));
    assert_eq!(first.stderr, fixture_text("seed_real.err"));
    let (rc, out, err) = read_fixture_result("seed_real");
    assert_eq!(
        (first.code, first.stdout.as_str(), first.stderr.as_str()),
        (rc, out.as_str(), err.as_str())
    );
    assert_eq!(
        sha256::hex(
            &fs::read(repo_root().join("research/receipts/xcii455-modular-close.md")).unwrap()
        ),
        XCII455_NEW_RECEIPT_SHA
    );
    compare_committed_seed_tree(&repo_root().join("research/failures"), &root);
    let second = run_bin("failure_store", &["--root", root_rel, "seed-real"]);
    assert_eq!(second.code, 0);
    assert_eq!(
        second.stdout,
        format!("seed-real: added=0 duplicate=31 root={root_rel}\n")
    );
    compare_committed_seed_tree(&repo_root().join("research/failures"), &root);
    clean_dir(&root);
}

// ---------------------------------------------------------------------------
// re_adjudicate --admit-only
// ---------------------------------------------------------------------------

#[test]
fn re_adjudicate_admit_only_matches_python_fixture() {
    let out_dir = target_dir("re_adj_out");
    clean_dir(&out_dir);
    fs::create_dir_all(&out_dir).unwrap();
    let src = repo_root().join("research/axis-a/observations/arm__bignum_add__BIGNUM_ADD_CORRECT");
    copy_dir(&src, &out_dir.join("arm__bignum_add__BIGNUM_ADD_CORRECT"));
    let out_str = out_dir.to_string_lossy().into_owned();
    let result = run_bin("re_adjudicate", &["--admit-only", "--out-dir", &out_str]);
    let (rc, stdout, stderr) = read_fixture_result("re_adjudicate_admit_only");
    assert_eq!(result.code, rc, "{}", result.stdout);
    assert_eq!(result.stdout, stdout);
    assert_eq!(result.stderr, stderr);
    clean_dir(&out_dir);

    // An admitted synthetic observation yields an admitted summary.
    let _guard = BOUND_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    ensure_bound_obs_unlocked();
    let out2 = target_dir("re_adj_admitted");
    clean_dir(&out2);
    fs::create_dir_all(&out2).unwrap();
    let obs_dir = out2.join("arm__bignum_add__BIGNUM_ADD_CORRECT");
    fs::create_dir_all(&obs_dir).unwrap();
    fs::copy(
        target_dir("bound_obs/observation.json"),
        obs_dir.join("observation.json"),
    )
    .unwrap();
    let out2_str = out2.to_string_lossy().into_owned();
    let admitted = run_bin("re_adjudicate", &["--admit-only", "--out-dir", &out2_str]);
    assert_eq!(admitted.code, 0, "{}", admitted.stdout);
    assert!(admitted
        .stdout
        .contains("admitted arm.bignum_add.BIGNUM_ADD_CORRECT"));
    assert!(admitted.stdout.contains("admitted 1 refused 0"));
    clean_dir(&out2);
}

// ---------------------------------------------------------------------------
// Helper-level parity: gzip/xz, identities, evidence adjudication, lifecycle
// ---------------------------------------------------------------------------

#[test]
fn gzip_xz_identity_and_adjudication_helpers() {
    // gzip round-trip and Python gzip header shape.
    let raw = b"capture log line\nwith two lines\n";
    let compressed = eu::gzip_compress9(raw).unwrap();
    assert_eq!(compressed[0], 0x1f);
    assert_eq!(compressed[1], 0x8b);
    assert_eq!(compressed[2], 0x08);
    assert_eq!(&compressed[4..8], &[0, 0, 0, 0]);
    assert_eq!(compressed[9], 0xff);
    assert_eq!(eu::gzip_decompress(&compressed).unwrap(), raw);
    assert_eq!(eu::gzip_decompress(&compressed).unwrap(), raw);
    assert!(eu::gzip_decompress(b"not gzip").is_err());

    // xz decompression of the committed synthetic bundle transcript.
    let manifest =
        json::parse_exact(&fs::read(fixtures_dir().join("bundle/MANIFEST.json")).unwrap()).unwrap();
    let raw_sha = manifest
        .get("transcript")
        .and_then(|t| t.get_str("raw_sha256"))
        .unwrap_or("");
    let xz = fs::read(fixtures_dir().join("bundle/sealed.transcript.xz")).unwrap();
    let unpacked = eu::xz_decompress(&xz).unwrap();
    assert_eq!(sha256::hex(&unpacked), raw_sha);
    assert!(eu::xz_decompress(b"not xz").is_err());

    // Identity helpers reproduce the record's recorded identities.
    let record =
        json::parse_exact(&fs::read(fixtures_dir().join("bound/expected_record.json")).unwrap())
            .unwrap();
    let observation = record.get("observation").cloned().unwrap();
    let observation_sha = observation.get_str("sha256").unwrap_or("").to_string();
    let mut observation_without_sha = observation.clone();
    if let Some(map) = observation_without_sha.as_obj_mut() {
        map.remove("sha256");
    }
    assert_eq!(
        current_evidence::observation_identity(&observation_without_sha),
        Some(observation_sha.clone())
    );
    let verdict = record.get("verdict").cloned().unwrap();
    let verdict_sha = verdict.get_str("sha256").unwrap_or("").to_string();
    assert_eq!(
        current_evidence::verdict_identity(&verdict),
        Some(verdict_sha)
    );
    assert_eq!(
        current_evidence::observation_identity(&Json::object([("task", Json::Str("x".into()))])),
        None
    );

    // Adjudication-event parsing and binding.
    let capture_text = fs::read_to_string(fixtures_dir().join("bound/capture.log")).unwrap();
    let parsed = evidence_adjudication::parse_adjudication_event(&capture_text).unwrap();
    assert_eq!(parsed.get_str("theorem"), Some("BIGNUM_ADD_CORRECT"));
    let verdict_line = evidence_adjudication::parse_verdict_line(&capture_text).unwrap();
    assert_eq!(verdict_line.get_str("status"), Some("checked"));
    assert!(evidence_adjudication::parse_verdict_line("no line").is_none());
    let records = target_dir("helper_records");
    clean_dir(&records);
    fs::create_dir_all(&records).unwrap();
    let capture_copy = records.join("capture.log");
    fs::copy(fixtures_dir().join("bound/capture.log"), &capture_copy).unwrap();
    let gz = records.join("capture.log.gz");
    fs::write(
        &gz,
        eu::gzip_compress9(&fs::read(&capture_copy).unwrap()).unwrap(),
    )
    .unwrap();
    let record =
        json::parse_exact(&fs::read(fixtures_dir().join("bound/expected_record.json")).unwrap())
            .unwrap();
    let (entry, problems) = evidence_adjudication::adjudication_event_entry(
        "target/t11_131_2b/helper_records/capture.log.gz",
        &capture_text,
        "arm.bignum_add.BIGNUM_ADD_CORRECT",
        record
            .get("certificate")
            .unwrap()
            .get_str("sha256")
            .unwrap(),
        "9d9ec47e4885b1d3a26c56ebcdb18f56d6779833a21e8d053c848328d5c85c36",
        record.get("artifact").unwrap().get_str("sha256").unwrap(),
        record
            .get("statement")
            .unwrap()
            .get_str("file_sha256")
            .unwrap(),
        "165866e6f7596fa23ef977eb4eb4bac0e6692d466f04ea9781bd874576338f06",
    );
    assert!(problems.is_empty(), "{problems:?}");
    assert_eq!(
        entry.unwrap().get_str("answer_sha256"),
        record.get("certificate").unwrap().get_str("sha256")
    );
    // A changed certificate digest is refused.
    let (_, bad_problems) = evidence_adjudication::adjudication_event_entry(
        "target/t11_131_2b/helper_records/capture.log.gz",
        &capture_text,
        "arm.bignum_add.BIGNUM_ADD_CORRECT",
        &"0".repeat(64),
        "9d9ec47e4885b1d3a26c56ebcdb18f56d6779833a21e8d053c848328d5c85c36",
        record.get("artifact").unwrap().get_str("sha256").unwrap(),
        record
            .get("statement")
            .unwrap()
            .get_str("file_sha256")
            .unwrap(),
        "165866e6f7596fa23ef977eb4eb4bac0e6692d466f04ea9781bd874576338f06",
    );
    assert!(bad_problems
        .iter()
        .any(|p| p.contains("adjudication:answer_sha256-mismatch")));
    clean_dir(&records);

    // Self-containment scanner: forbidden constructs are reported, a clean
    // tiny OCaml expression has none, and the committed answer/statement pass.
    assert!(
        answer_self_containment::forbidden_constructs("let x = Obj.magic y")
            .iter()
            .any(|name| name == "Obj")
    );
    assert!(
        answer_self_containment::forbidden_constructs("let d = #load \"x\";;")
            .iter()
            .any(|name| name == "#load")
    );
    assert!(answer_self_containment::forbidden_constructs("let x = 1 + 2").is_empty());
    let answer = repo_root()
        .join("research/axis-a/observations/arm__bignum_add__BIGNUM_ADD_CORRECT/answer.fed");
    let statement = repo_root()
        .join("research/axis-a/observations/arm__bignum_add__BIGNUM_ADD_CORRECT/statement.txt");
    let (problems, scanned) = answer_self_containment::check_answer_files(
        &repo_root(),
        "arm.bignum_add.BIGNUM_ADD_CORRECT",
        &answer,
        &statement,
    )
    .expect("allowlist readable");
    assert!(problems.is_empty(), "{problems:?}");
    assert_eq!(scanned.get_str("status"), Some("self_contained"));

    // Lifecycle replay over the committed event stream.
    let events =
        eu::read_json(&repo_root().join("research/receipts/supersession-events.json")).unwrap();
    let ctx = eu::EvidenceContext::default_root();
    let (states, lifecycle_problems) = evidence_lifecycle::replay_lifecycle_events(
        &ctx,
        &events,
        &repo_root().join("research/receipts/supersession-events.json"),
        true,
        &repo_root().join("research/axis-a/artifact-bindings.csv"),
    );
    assert!(lifecycle_problems.is_empty(), "{lifecycle_problems:?}");
    assert!(!states.is_empty());

    // Key helpers reproduce the fixture record's keys.
    let keys = record.get("keys").unwrap();
    let ctx = eu::EvidenceContext::default_root();
    let recomputed = evidence_bound::recompute_bound_observation(&ctx, &record, true, None);
    assert!(recomputed.problems.is_empty(), "{:?}", recomputed.problems);
    assert_eq!(
        recomputed.recomputed.get_str("K_proof"),
        keys.get_str("K_proof")
    );
    assert_eq!(
        recomputed.recomputed.get_str("K_construction"),
        keys.get_str("K_construction")
    );
    assert_eq!(
        recomputed.recomputed.get_str("K_observation"),
        keys.get_str("K_observation")
    );
}
