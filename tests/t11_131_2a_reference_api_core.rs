//! T11.131.2a integration tests for the native reference-API core and its
//! developer dependencies.
//!
//! Every test runs without Python. Recorded parity fixtures under
//! `tests/fixtures/t11_131_2a/` were captured read-only from the existing
//! Python tools before this port and are committed; the Rust implementations
//! must match them byte-for-byte. The deferred `tools/evidence_dimensions.py`
//! blockers were closed natively in T11.131.2b (see
//! `tests/t11_131_2b_evidence_dimensions.rs`).

use std::fs;
use std::path::PathBuf;
use std::process::Command;

use tekmerion::tools::claim_assessment;
use tekmerion::tools::failure_store::{self, FailureStore};
use tekmerion::tools::json::{self, Json};
use tekmerion::tools::schema_validate;
use tekmerion::tools::sha256;

const FIXTURES: &str = "tests/fixtures/t11_131_2a";

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn bin_path(name: &str) -> PathBuf {
    PathBuf::from(match name {
        "tekmerion_api" => env!("CARGO_BIN_EXE_tekmerion_api"),
        "failure_store" => env!("CARGO_BIN_EXE_failure_store"),
        "supersession" => env!("CARGO_BIN_EXE_supersession"),
        "claim_assessment" => env!("CARGO_BIN_EXE_claim_assessment"),
        "claim_range_check" => env!("CARGO_BIN_EXE_claim_range_check"),
        "coverage_lattice" => env!("CARGO_BIN_EXE_coverage_lattice"),
        "dependency_closure" => env!("CARGO_BIN_EXE_dependency_closure"),
        "bound_observation" => env!("CARGO_BIN_EXE_bound_observation"),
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
    for key in [
        "TEKMERION_REFCHECK",
        "TEKMERION_ADJUDICATE",
        "TEKMERION_CEGIS",
        "TEKMERION_OBLIGATIONS",
    ] {
        command.env_remove(key);
    }
    let output = command.output().expect("spawn rust binary");
    RunResult {
        code: output.status.code().unwrap_or(-1),
        stdout: String::from_utf8_lossy(&output.stdout).into_owned(),
        stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
    }
}

fn fixture(name: &str) -> String {
    fs::read_to_string(repo_root().join(FIXTURES).join(name)).expect("fixture")
}

fn fixture_json(name: &str) -> Json {
    json::parse_exact(fixture(name).as_bytes()).expect("fixture json")
}

fn assert_canonical_envelope(stdout: &str) -> Json {
    assert!(stdout.ends_with('\n'));
    assert!(!stdout.contains("Traceback"));
    let body = json::parse_exact(stdout.trim_end().as_bytes()).expect("envelope json");
    assert_eq!(json::encode(&body), stdout.trim_end());
    let schema = json::parse_exact(
        &fs::read(repo_root().join("schemas/tekmerion.api-response.v1.json")).unwrap(),
    )
    .unwrap();
    assert_eq!(
        schema_validate::validate(&schema, &body),
        Vec::<String>::new()
    );
    body
}

fn assert_schema(result: &Json, schema_file: &str) {
    let schema =
        json::parse_exact(&fs::read(repo_root().join("schemas").join(schema_file)).unwrap())
            .unwrap();
    assert_eq!(
        schema_validate::validate(&schema, result),
        Vec::<String>::new(),
        "{schema_file}"
    );
}

fn assert_api_fixture_exact(args: &[&str], fixture_name: &str, expected_code: i32, schema: &str) {
    let mut full = vec!["--repo", "."];
    full.extend_from_slice(args);
    let result = run_bin("tekmerion_api", &full);
    assert_eq!(result.code, expected_code, "stderr={}", result.stderr);
    assert_eq!(result.stdout, fixture(fixture_name), "{args:?}");
    let body = assert_canonical_envelope(&result.stdout);
    assert_schema(body.get("result").unwrap(), schema);
    assert_eq!(
        body.get("trust_boundary")
            .unwrap()
            .get_bool("mutates_repository"),
        Some(false)
    );
}

#[test]
fn api_parity_fixtures_match_byte_for_byte() {
    assert_api_fixture_exact(
        &["capabilities"],
        "api_capabilities.json",
        0,
        "tekmerion.capabilities-result.v1.json",
    );
    assert_api_fixture_exact(
        &[
            "claim.assess",
            "--claim",
            "research/assessments/claims/variant-a-generalises.claim.json",
        ],
        "api_claim_assess_variant.json",
        1,
        "tekmerion.claim-assessment-result.v1.json",
    );
    assert_api_fixture_exact(
        &["failure.list"],
        "api_failure_list.json",
        0,
        "tekmerion.failure-result.v1.json",
    );
    assert_api_fixture_exact(
        &["failure.graph"],
        "api_failure_graph.json",
        0,
        "tekmerion.failure-result.v1.json",
    );
    assert_api_fixture_exact(
        &["failure.negative"],
        "api_failure_negative.json",
        0,
        "tekmerion.failure-result.v1.json",
    );
    assert_api_fixture_exact(
        &["failure.show", "--id", "317fe20b63c4"],
        "api_failure_show_variant.json",
        0,
        "tekmerion.failure-result.v1.json",
    );
    assert_api_fixture_exact(
        &["coverage.summary"],
        "api_coverage_summary.json",
        0,
        "tekmerion.coverage-summary-result.v1.json",
    );
    assert_api_fixture_exact(
        &[
            "obstruction.analyze",
            "--claim",
            "research/assessments/claims/variant-a-generalises.claim.json",
        ],
        "api_obstruction_claim_variant.json",
        0,
        "tekmerion.obstruction-analysis-result.v1.json",
    );
    assert_api_fixture_exact(
        &[
            "obstruction.analyze",
            "--task",
            "arm.bignum_add.BIGNUM_ADD_CORRECT",
        ],
        "api_obstruction_task_arm.json",
        0,
        "tekmerion.obstruction-analysis-result.v1.json",
    );
    assert_api_fixture_exact(
        &[
            "proof.adjudicate",
            "--answer",
            "tests/fixtures/api/adjudicate.answer.txt",
            "--transcript",
            "tests/fixtures/api/adjudicate.transcript.txt",
            "--exit-code",
            "0",
            "--theorem",
            "BIGNUM_ADD_CORRECT",
            "--conclusion-sha256",
            "1111111111111111111111111111111111111111111111111111111111111111",
            "--object-sha256",
            "2222222222222222222222222222222222222222222222222222222222222222",
        ],
        "api_proof_adjudicate_add.json",
        0,
        "tekmerion.proof-adjudicate-result.v1.json",
    );
    assert_api_fixture_exact(
        &["certificate.synthesize"],
        "api_certificate_synthesize.json",
        0,
        "tekmerion.certificate-synthesis-result.v1.json",
    );
    assert_api_fixture_exact(
        &["verification.diagnostics"],
        "api_verification_diagnostics.json",
        0,
        "tekmerion.verification-diagnostics-result.v1.json",
    );
}

#[test]
fn api_proof_check_matches_recorded_fixture_except_wall_timings() {
    let result = run_bin(
        "tekmerion_api",
        &[
            "--repo",
            ".",
            "proof.check",
            "--cert",
            "tests/fixtures/native/add_comm_8.cert",
        ],
    );
    assert_eq!(result.code, 0, "stderr={}", result.stderr);
    let body = assert_canonical_envelope(&result.stdout);
    let live = body.get("result").unwrap().clone();
    assert_schema(&live, "tekmerion.proof-check-result.v1.json");
    let recorded = fixture_json("api_proof_check_add.json")
        .get("result")
        .cloned()
        .unwrap();
    let mut live_norm = live;
    let mut recorded_norm = recorded;
    normalize_timings(&mut live_norm);
    normalize_timings(&mut recorded_norm);
    assert_eq!(live_norm, recorded_norm);
}

fn normalize_timings(value: &mut Json) {
    if let Json::Obj(map) = value {
        if let Some(ms) = map.get_mut("ms") {
            *ms = Json::Null;
        }
        if let Some(stdout) = map.get_mut("stdout") {
            *stdout = Json::Str("<masked-timings>".into());
        }
        for child in map.values_mut() {
            normalize_timings(child);
        }
    } else if let Json::Arr(items) = value {
        for item in items {
            normalize_timings(item);
        }
    }
}

#[test]
fn evidence_dimensions_surface_is_native_and_matches_fixtures() {
    // withholding.status: the native validator matches the recorded Python
    // success envelope byte-for-byte.
    let result = run_bin("tekmerion_api", &["--repo", ".", "withholding.status"]);
    assert_eq!(result.code, 0, "stderr={}", result.stderr);
    assert_eq!(result.stdout, fixture("api_withholding_status.json"));
    let body = assert_canonical_envelope(&result.stdout);
    assert_eq!(body.get_bool("ok"), Some(true));
    assert_eq!(body.get_str("status"), Some("ok"));
    let result_json = body.get("result").unwrap();
    assert_eq!(result_json.get_i64("accepted"), Some(12));
    assert_eq!(result_json.get_i64("record_count"), Some(12));
    assert_eq!(
        result_json.get_str("protocol"),
        Some("target-proof-withholding")
    );
    assert_eq!(
        result_json.get("validator").unwrap().get_i64("exit"),
        Some(0)
    );

    // claim.assess on the x86 claim: construction_record digest mismatch is
    // STALE; evidence_bundle is validated natively.
    let result = run_bin(
        "tekmerion_api",
        &[
            "--repo",
            ".",
            "claim.assess",
            "--claim",
            "research/assessments/claims/x86-bignum-madd-checked.claim.json",
        ],
    );
    assert_eq!(result.code, 1);
    let body = assert_canonical_envelope(&result.stdout);
    let result_json = body.get("result").unwrap();
    assert_eq!(result_json.get_str("status"), Some("STALE"));
    let assessment = result_json.get("assessment").unwrap();
    let required = assessment.get_array("required").unwrap();
    let construction = required
        .iter()
        .find(|role| role.get_str("role") == Some("construction_record"))
        .unwrap();
    assert_eq!(construction.get_str("state"), Some("digest_mismatch"));
    let bundle = required
        .iter()
        .find(|role| role.get_str("role") == Some("evidence_bundle"))
        .unwrap();
    assert_eq!(bundle.get_str("state"), Some("validated"));
    assert!(!bundle
        .get_str("capability")
        .unwrap_or("")
        .starts_with("deferred-authority:evidence_dimensions:"));
    assert!(required
        .iter()
        .any(|role| role.get_str("state") == Some("validated")));
    let residual = assessment.get_array("residual").unwrap();
    assert!(!residual
        .iter()
        .any(|item| item.get_str("class") == Some("MissingCapability")));
    assert!(residual
        .iter()
        .any(|item| item.get_str("class") == Some("MissingEvidence")));
    let suggestions = result_json.get_array("suggestions").unwrap();
    assert!(suggestions.iter().all(|item| {
        item.get_bool("is_evidence") == Some(false)
            && item.get_bool("admitted") == Some(false)
            && item.get_bool("checked") == Some(false)
    }));
    assert_eq!(
        result_json
            .get("promotion")
            .unwrap()
            .get_bool("evidence_from_suggestions"),
        Some(false)
    );

    // evidence.status aggregates the same deferred claim without hiding it.
    let result = run_bin(
        "tekmerion_api",
        &[
            "--repo",
            ".",
            "evidence.status",
            "--task",
            "x86.bignum_madd.BIGNUM_MADD_CORRECT",
        ],
    );
    assert_eq!(result.code, 0);
    let body = assert_canonical_envelope(&result.stdout);
    let result_json = body.get("result").unwrap();
    assert_eq!(result_json.get_str("status"), Some("unresolved"));
    let claims = result_json.get_array("claims").unwrap();
    let x86 = claims
        .iter()
        .find(|row| row.get_str("id") == Some("x86-bignum-madd-checked"))
        .unwrap();
    assert_eq!(x86.get_str("status"), Some("STALE"));
    assert_eq!(x86.get_bool("mechanism_supported"), Some(true));
    assert_eq!(x86.get_array("validated_roles").unwrap().len(), 1);
    assert_eq!(x86.get_i64("residual_count"), Some(1));
    let variant = claims
        .iter()
        .find(|row| row.get_str("id") == Some("variant-a-generalises"))
        .unwrap();
    assert_eq!(variant.get_str("status"), Some("UNRESOLVED"));
    assert_eq!(variant.get_array("validated_roles").unwrap().len(), 1);
    assert_eq!(result_json.get_array("failures").unwrap().len(), 5);
    assert_eq!(result_json.get_array("superseded").unwrap().len(), 1);
}

#[test]
fn claim_assessment_validates_evidence_bundle_natively() {
    let temp = std::env::temp_dir().join(format!(
        "tekmerion-ca-test-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir_all(&temp).unwrap();
    let bundle = temp.join("bundle.json");
    fs::write(&bundle, b"{\"task\":\"x86.t.T\"}").unwrap();
    let digest = sha256::hex(b"{\"task\":\"x86.t.T\"}");
    let claim = Json::object([
        ("schema", Json::Str("tekmerion.claim/1".into())),
        ("id", Json::Str("deferred-kind".into())),
        ("statement", Json::Str("prose only".into())),
        (
            "target",
            Json::object([
                ("kind", Json::Str("theorem".into())),
                ("name", Json::Str("T".into())),
                ("task", Json::Str("x86.t.T".into())),
            ]),
        ),
        ("transition", Json::Str("checked".into())),
        (
            "required",
            Json::array([Json::object([
                ("role", Json::Str("bundle".into())),
                ("kind", Json::Str("evidence_bundle".into())),
                ("path", Json::Str(bundle.to_string_lossy().into_owned())),
                ("sha256", Json::Str(digest)),
            ])]),
        ),
    ]);
    let validated = claim_assessment::validate_claim_schema(&claim).unwrap();
    let assessment = claim_assessment::assess_claim(&validated, &temp);
    assert_eq!(assessment.get_str("status"), Some("UNRESOLVED"));
    let role = &assessment.get_array("required").unwrap()[0];
    assert_eq!(role.get_str("state"), Some("invalid"));
    assert!(role
        .get_str("detail")
        .unwrap()
        .starts_with("evidence-bundle-refused"));
    assert!(!role
        .get_str("capability")
        .unwrap_or("")
        .starts_with("deferred-authority:evidence_dimensions:"));
    let residual = assessment.get_array("residual").unwrap();
    assert!(residual
        .iter()
        .any(|item| item.get_str("class") == Some("MissingEvidence")));
    assert!(!residual
        .iter()
        .any(|item| item.get_str("class") == Some("MissingCapability")));
    let _ = fs::remove_dir_all(&temp);
}

#[test]
fn api_errors_exit_codes_and_path_confinement() {
    // Unknown operation -> 4 / unknown-operation.
    let result = run_bin("tekmerion_api", &["--repo", ".", "bogus.operation"]);
    assert_eq!(result.code, 4);
    let body = assert_canonical_envelope(&result.stdout);
    assert_eq!(body.get_str("operation"), Some("bogus.operation"));
    assert_eq!(
        body.get("error").unwrap().get_str("code"),
        Some("unknown-operation")
    );
    assert_eq!(body.get_bool("ok"), Some(false));

    // Missing operation -> 2 / invalid-input.
    let result = run_bin("tekmerion_api", &["--repo", "."]);
    assert_eq!(result.code, 2);
    let body = assert_canonical_envelope(&result.stdout);
    assert_eq!(body.get_str("operation"), Some("unknown"));
    assert_eq!(
        body.get("error").unwrap().get_str("code"),
        Some("invalid-input")
    );

    // Unknown option -> 2.
    let result = run_bin("tekmerion_api", &["--repo", ".", "capabilities", "--wat"]);
    assert_eq!(result.code, 2);
    let body = assert_canonical_envelope(&result.stdout);
    assert_eq!(body.get_str("operation"), Some("capabilities"));

    // Repeated flag -> 2.
    let result = run_bin(
        "tekmerion_api",
        &[
            "--repo",
            ".",
            "claim.assess",
            "--claim",
            "a",
            "--claim",
            "b",
        ],
    );
    assert_eq!(result.code, 2);

    // Absolute path -> refused (5) before touch.
    let result = run_bin(
        "tekmerion_api",
        &["--repo", ".", "claim.assess", "--claim", "/etc/passwd"],
    );
    assert_eq!(result.code, 5);
    let body = assert_canonical_envelope(&result.stdout);
    let error = body.get("error").unwrap();
    assert_eq!(error.get_str("code"), Some("refused"));
    assert_eq!(
        error.get("detail").unwrap().get_str("reason"),
        Some("absolute-path")
    );

    // Parent traversal -> refused (5).
    let result = run_bin(
        "tekmerion_api",
        &["--repo", ".", "claim.assess", "--claim", "../outside.json"],
    );
    assert_eq!(result.code, 5);
    let body = assert_canonical_envelope(&result.stdout);
    assert_eq!(
        body.get("error")
            .unwrap()
            .get("detail")
            .unwrap()
            .get_str("reason"),
        Some("parent-traversal")
    );

    // Missing file -> not-found (3).
    let result = run_bin(
        "tekmerion_api",
        &[
            "--repo",
            ".",
            "claim.assess",
            "--claim",
            "no/such/claim.json",
        ],
    );
    assert_eq!(result.code, 3);
    let body = assert_canonical_envelope(&result.stdout);
    assert_eq!(
        body.get("error").unwrap().get_str("code"),
        Some("not-found")
    );

    // Task validation: path separator refused, malformed invalid.
    let result = run_bin(
        "tekmerion_api",
        &["--repo", ".", "evidence.status", "--task", "../x"],
    );
    assert_eq!(result.code, 5);
    let result = run_bin(
        "tekmerion_api",
        &["--repo", ".", "evidence.status", "--task", "notatask"],
    );
    assert_eq!(result.code, 2);

    // Ambiguous failure id prefix -> invalid-input (2).
    let result = run_bin(
        "tekmerion_api",
        &["--repo", ".", "failure.show", "--id", "0"],
    );
    assert_eq!(result.code, 2);
    let body = assert_canonical_envelope(&result.stdout);
    assert_eq!(
        body.get("error").unwrap().get_str("message"),
        Some("the id prefix is ambiguous")
    );
    assert!(
        body.get("error")
            .unwrap()
            .get("detail")
            .unwrap()
            .get_array("matches")
            .unwrap()
            .len()
            > 1
    );

    // Missing event -> not-found (3).
    let result = run_bin(
        "tekmerion_api",
        &["--repo", ".", "failure.show", "--id", "ffffffffffff"],
    );
    assert_eq!(result.code, 3);

    // Positional id for failure.show is accepted.
    let result = run_bin(
        "tekmerion_api",
        &["--repo", ".", "failure.show", "317fe20b63c4"],
    );
    assert_eq!(result.code, 0);

    // proof.adjudicate refuses stdin and bad hex/exit code.
    let result = run_bin(
        "tekmerion_api",
        &[
            "--repo",
            ".",
            "proof.adjudicate",
            "--answer",
            "tests/fixtures/api/adjudicate.answer.txt",
            "--transcript",
            "-",
            "--exit-code",
            "0",
            "--theorem",
            "T",
            "--conclusion-sha256",
            "1111111111111111111111111111111111111111111111111111111111111111",
            "--object-sha256",
            "2222222222222222222222222222222222222222222222222222222222222222",
        ],
    );
    assert_eq!(result.code, 2);
    let result = run_bin(
        "tekmerion_api",
        &[
            "--repo",
            ".",
            "proof.adjudicate",
            "--answer",
            "tests/fixtures/api/adjudicate.answer.txt",
            "--transcript",
            "tests/fixtures/api/adjudicate.transcript.txt",
            "--exit-code",
            "99999999999",
            "--theorem",
            "T",
            "--conclusion-sha256",
            "1111111111111111111111111111111111111111111111111111111111111111",
            "--object-sha256",
            "2222222222222222222222222222222222222222222222222222222222222222",
        ],
    );
    assert_eq!(result.code, 2);

    // obstruction.analyze requires exactly one of --claim or --task.
    let result = run_bin(
        "tekmerion_api",
        &[
            "--repo",
            ".",
            "obstruction.analyze",
            "--task",
            "arm.bignum_add.BIGNUM_ADD_CORRECT",
            "--claim",
            "research/assessments/claims/variant-a-generalises.claim.json",
        ],
    );
    assert_eq!(result.code, 2);
}

#[test]
fn tool_cli_parity_fixtures() {
    let root = repo_root();
    let root_str = root.to_string_lossy().into_owned();

    // supersession --validate --json / --status --json
    let result = run_bin(
        "supersession",
        &["--repo", &root_str, "--validate", "--json"],
    );
    assert_eq!(result.code, 0);
    assert_eq!(result.stdout, fixture("supersession_validate.json"));
    let result = run_bin(
        "supersession",
        &[
            "--repo",
            &root_str,
            "--status",
            "x86.bignum_madd.BIGNUM_MADD_CORRECT",
            "--json",
        ],
    );
    assert_eq!(result.code, 0);
    assert_eq!(result.stdout, fixture("supersession_status_x86.json"));

    // claim_assessment --json on the variant claim
    let result = run_bin(
        "claim_assessment",
        &[
            "--repo",
            &root_str,
            "--claim",
            "research/assessments/claims/variant-a-generalises.claim.json",
            "--json",
        ],
    );
    assert_eq!(result.code, 1);
    assert_eq!(result.stdout, fixture("claim_assessment_variant.json"));
    let self_test = run_bin("claim_assessment", &["--self-test"]);
    assert_eq!(self_test.code, 0);
    assert!(self_test
        .stdout
        .contains("claim_assessment self-test ok: 4 cases"));

    // failure store views
    for (args, fixture_name) in [
        (
            vec!["--root", "research/failures", "list"],
            "failure_store_list.txt",
        ),
        (
            vec!["--root", "research/failures", "graph"],
            "failure_store_graph.txt",
        ),
        (
            vec!["--root", "research/failures", "negative"],
            "failure_store_negative.txt",
        ),
        (
            vec!["--root", "research/failures", "verify"],
            "failure_store_verify.txt",
        ),
        (
            vec!["--root", "research/failures", "show", "317fe20b63c4"],
            "failure_store_show_317fe20b63c4.txt",
        ),
    ] {
        let result = run_bin("failure_store", &args);
        assert_eq!(result.code, 0, "{args:?} stderr={}", result.stderr);
        assert_eq!(result.stdout, fixture(fixture_name), "{args:?}");
    }

    // seed-real is native: it writes the 31 deterministic records and a repeat
    // run reports duplicates (tested further in t11_131_2b_evidence_dimensions).
    let seed_root = std::env::temp_dir().join(format!(
        "tekmerion-seed-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    let seed_str = seed_root.to_string_lossy().into_owned();
    let result = run_bin("failure_store", &["--root", &seed_str, "seed-real"]);
    assert_eq!(result.code, 0, "stderr={}", result.stderr);
    assert!(result
        .stdout
        .contains("seed-real: added=31 duplicate=0 root="));
    let repeat = run_bin("failure_store", &["--root", &seed_str, "seed-real"]);
    assert_eq!(repeat.code, 0, "stderr={}", repeat.stderr);
    assert!(repeat.stdout.contains("added=0 duplicate=31"));
    let _ = fs::remove_dir_all(&seed_root);
}

#[test]
fn coverage_lattice_matches_committed_outputs() {
    let root = repo_root();
    let out_dir = std::env::temp_dir().join(format!(
        "tekmerion-lattice-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir_all(&out_dir).unwrap();
    let out_csv = out_dir.join("coverage-lattice.csv");
    let out_md = out_dir.join("coverage-lattice.md");
    let result = run_bin(
        "coverage_lattice",
        &[
            "--out-csv",
            out_csv.to_str().unwrap(),
            "--out-md",
            out_md.to_str().unwrap(),
            "--expect-unsupported",
            "606",
            "--print-summary",
        ],
    );
    assert_eq!(result.code, 0, "stderr={}", result.stderr);
    assert_eq!(
        fs::read(&out_csv).unwrap(),
        fs::read(root.join("research/axis-a/coverage-lattice.csv")).unwrap()
    );
    assert_eq!(
        fs::read(&out_md).unwrap(),
        fs::read(root.join("research/axis-a/coverage-lattice.md")).unwrap()
    );
    assert!(result.stdout.starts_with("LATTICE_ROWS 606\nPER_OP\n"));
    assert!(result.stdout.contains("DIFFICULTY_HIST"));
    assert!(result.stdout.contains("BLOCKERS"));

    // Guardrail: a mismatched expected count refuses.
    let result = run_bin(
        "coverage_lattice",
        &[
            "--out-csv",
            out_csv.to_str().unwrap(),
            "--out-md",
            out_md.to_str().unwrap(),
            "--expect-unsupported",
            "1",
        ],
    );
    assert_eq!(result.code, 2);
    assert!(result
        .stderr
        .contains("expected 1 unsupported rows, found 606"));
    let _ = fs::remove_dir_all(&out_dir);
}

#[test]
fn dependency_closure_audit_matches_committed_outputs_and_blocks_substitution() {
    let root = repo_root();
    let out_dir = std::env::temp_dir().join(format!(
        "tekmerion-dc-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir_all(&out_dir).unwrap();
    let out_csv = out_dir.join("evidence-record-completeness.csv");
    let result = run_bin(
        "dependency_closure",
        &["--audit", "--out", out_csv.to_str().unwrap()],
    );
    assert_eq!(result.code, 0, "stderr={}", result.stderr);
    for ext in ["csv", "md", "json"] {
        assert_eq!(
            fs::read(out_dir.join(format!("evidence-record-completeness.{ext}"))).unwrap(),
            fs::read(root.join(format!(
                "research/axis-a/evidence-record-completeness.{ext}"
            )))
            .unwrap(),
            "{ext}"
        );
    }
    assert!(result.stdout.contains("evidence_record_complete 259/292"));
    assert!(result.stdout.contains("class policy-superseded 15"));
    assert!(result
        .stdout
        .contains("class recoverable-from-stored-bytes 0"));
    assert!(result.stdout.contains("class permanently-unrecorded 231"));

    let self_test = run_bin("dependency_closure", &["--self-test"]);
    assert_eq!(self_test.code, 0);
    assert!(self_test
        .stdout
        .contains("self_test ok rows=292 evidence_record_complete=259/292"));

    // --substitution-control is native. On this host the committed observation's
    // semantics model is unreadable so the baseline is refused (rc 2); where it
    // is readable the control runs and refuses the tampered certificate (rc 0).
    let control = run_bin(
        "dependency_closure",
        &[
            "--substitution-control",
            "arm.bignum_add.BIGNUM_ADD_CORRECT",
        ],
    );
    assert!(!control.stdout.contains("BLOCKED"));
    let baseline_refused = control.code == 2
        && control
            .stdout
            .contains("refusing: baseline record is not admitted");
    let tamper_refused = control.code == 0
        && control
            .stdout
            .contains("substitution_control accepted=false");
    assert!(
        baseline_refused || tamper_refused,
        "code={} stdout={}",
        control.code,
        control.stdout
    );
    let _ = fs::remove_dir_all(&out_dir);
}

#[test]
fn failure_store_core_append_only_and_index_reproduction() {
    let root = repo_root();
    // Read-only index reproduction against the committed store.
    let store = FailureStore::new(root.join("research/failures"), Some(root.clone()));
    let index = store.index().unwrap();
    let committed =
        json::parse_exact(&fs::read(root.join("research/failures/index.json")).unwrap()).unwrap();
    assert_eq!(index, committed);
    assert!(store.verify().is_empty());
    let drift = store.provenance_drift();
    assert!(drift.iter().any(|item| {
        item.get_str("event_id")
            == Some("c39def44e61a0dd28bd82bf1d344f1556de44627e6f35022ebb18e61f6fbb068")
            && item.get_str("path") == Some("src/tools/emit.rs")
    }));

    // Synthetic append-only behaviour in a temp store.
    let temp = std::env::temp_dir().join(format!(
        "tekmerion-fs-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir_all(&temp).unwrap();
    let synthetic = FailureStore::new(&temp, None);
    let outcome = Json::object([
        ("type", Json::Str("residual".into())),
        ("residual", Json::Str("r".into())),
    ]);
    let derived = failure_store::classify(&outcome).unwrap();
    let event = Json::object([
        ("schema", Json::Str(failure_store::SCHEMA_EVENT.into())),
        ("record_class", Json::Str("observation".into())),
        ("recorded_at", Json::Str("2026-12-10".into())),
        ("attempt", Json::Str("test/attempt".into())),
        ("parent", Json::Null),
        ("obligation", Json::Str("synthetic test obligation".into())),
        ("context", Json::Str("synthetic test context".into())),
        ("backend", Json::Str("synthetic test backend".into())),
        (
            "before",
            Json::object([("state", Json::Str("before".into()))]),
        ),
        ("outcome", outcome),
        (
            "operation",
            Json::object([("name", Json::Str("op".into()))]),
        ),
        ("dependencies", Json::array([])),
        (
            "cost",
            Json::object([
                ("wall_millis", Json::Null),
                ("memory_bytes", Json::Null),
                ("steps", Json::Null),
            ]),
        ),
        (
            "provenance",
            Json::array([Json::object([
                ("role", Json::Str("test".into())),
                ("path", Json::Str("test/source.json".into())),
                ("sha256", Json::Str("0".repeat(64))),
            ])]),
        ),
        (
            "retention",
            Json::object([
                ("tier", Json::Str("structured".into())),
                ("artifact", Json::Null),
            ]),
        ),
        (
            "replay",
            Json::object([
                ("status", Json::Str("not-recorded".into())),
                ("reason", Json::Str("synthetic test".into())),
            ]),
        ),
        (
            "observation",
            Json::object([("status", Json::Str("synthetic".into()))]),
        ),
        (
            "epistemic",
            Json::object([
                ("category", Json::Str(derived.category.into())),
                ("logical_invalidity", Json::Bool(derived.logical_invalidity)),
                ("note", Json::Str("synthetic test record".into())),
            ]),
        ),
    ]);
    let (id, added) = synthetic.add_event(&event).unwrap();
    assert!(added);
    let raw = fs::read(synthetic.path_for("event", &id).unwrap()).unwrap();
    assert_eq!(sha256::hex(&raw), id);
    let (again, added_again) = synthetic.add_event(&event).unwrap();
    assert_eq!(again, id);
    assert!(!added_again);
    // Corrupting the file makes a re-add an append-only violation and verify fail.
    fs::write(
        synthetic.path_for("event", &id).unwrap(),
        b"{\"tampered\":true}",
    )
    .unwrap();
    assert!(synthetic.add_event(&event).is_err());
    assert!(synthetic.verify().iter().any(|p| p.contains("mismatch")));
    let _ = fs::remove_dir_all(&temp);
}

#[test]
fn claim_range_check_git_logic_and_python_checker_refusal() {
    let root = repo_root();
    let root_str = root.to_string_lossy().into_owned();
    // An explicitly requested Python checker is refused (no Python runtime).
    let result = run_bin(
        "claim_range_check",
        &[
            "--repo",
            &root_str,
            "--base",
            "62e77b6afbf58e64d300dcdb570d1b87438ca67e",
            "--head",
            "51ba8d2214bd08e76286ca2ade67b74ec37edcc1",
            "--checker",
            "tools/commit_subject_check.py",
        ],
    );
    assert_eq!(result.code, 2);
    assert!(result
        .stderr
        .contains("refusing to invoke a Python checker"));

    // A native checker executable works through the same interface on a temp repo.
    let temp = std::env::temp_dir().join(format!(
        "tekmerion-range-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir_all(&temp).unwrap();
    let git = |args: &[&str]| {
        let output = Command::new("git")
            .current_dir(&temp)
            .args(args)
            .env("GIT_AUTHOR_NAME", "test")
            .env("GIT_AUTHOR_EMAIL", "test@example.invalid")
            .env("GIT_COMMITTER_NAME", "test")
            .env("GIT_COMMITTER_EMAIL", "test@example.invalid")
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "git {args:?}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
    };
    git(&["init", "-q"]);
    fs::write(temp.join("file.txt"), b"one\n").unwrap();
    git(&["add", "file.txt"]);
    git(&[
        "-c",
        "commit.gpgsign=false",
        "commit",
        "-q",
        "-m",
        "T: test commit",
    ]);
    let checker = temp.join("checker.sh");
    fs::write(&checker, "#!/bin/sh\nexit 0\n").unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&checker, fs::Permissions::from_mode(0o755)).unwrap();
    }
    let result = run_bin(
        "claim_range_check",
        &[
            "--repo",
            temp.to_str().unwrap(),
            "--head",
            "HEAD",
            "--checker",
            checker.to_str().unwrap(),
        ],
    );
    assert_eq!(result.code, 0, "stderr={}", result.stderr);
    assert!(result.stdout.contains("checked 1 commit(s)"));
    assert!(result.stdout.ends_with("PASS\n"));
    let _ = fs::remove_dir_all(&temp);
}

#[test]
fn bound_observation_cli_refuses_missing_capture_inputs() {
    let temp = std::env::temp_dir().join(format!(
        "tekmerion-bo-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir_all(&temp).unwrap();
    let file = temp.join("file");
    fs::write(&file, b"x").unwrap();
    let digest = sha256::hex(b"x");
    fs::write(
        temp.join("manifest.txt"),
        format!(
            "task=x86.a.T\narch=x86\nobject=file sha256={digest}\nstatement=file sha256={digest}\nanswer_fed=file sha256={digest}\nanswer=file sha256={digest}\nadjudicator=file sha256={digest}\n"
        ),
    )
    .unwrap();
    let log = temp.join("capture.log");
    fs::write(&log, b"capture\n").unwrap();
    let file_s = file.to_string_lossy().into_owned();
    let temp_s = temp.to_string_lossy().into_owned();
    let obs = temp.join("obs");
    let result = run_bin(
        "bound_observation",
        &[
            "--task",
            "x86.a.T",
            "--capture-workdir",
            &temp_s,
            "--capture-log",
            log.to_str().unwrap(),
            "--observation-dir",
            obs.to_str().unwrap(),
            "--adjudicator",
            &file_s,
            "--object",
            &file_s,
            "--statement",
            &file_s,
            "--answer",
            &file_s,
            "--exposure",
            "unknown",
        ],
    );
    // Preflight passes; the build then refuses (rc 1) on the missing OCaml
    // toolchain rather than returning a blocker or writing a record.
    assert_eq!(result.code, 1, "stderr={}", result.stderr);
    assert!(!result.stdout.contains("BLOCKED"));
    assert!(result.stderr.contains("refusing:"));
    assert!(!obs.join("bound-observation.json").exists());
    let _ = fs::remove_dir_all(&temp);
}

#[test]
fn schemas_are_present_and_match_embedded_canonical_copies() {
    let result = run_bin("tekmerion_api", &["--repo", ".", "capabilities"]);
    let body = json::parse_exact(result.stdout.as_bytes()).unwrap();
    let rows = body.get("result").unwrap().get_array("schemas").unwrap();
    assert_eq!(rows.len(), 13);
    for row in rows {
        assert_eq!(row.get_bool("present"), Some(true));
        assert_eq!(row.get_bool("matches_canonical"), Some(true), "{row:?}");
        let path = row.get_str("path").unwrap();
        let digest = sha256::hex(&fs::read(repo_root().join(path)).unwrap());
        assert_eq!(row.get_str("sha256"), Some(digest.as_str()));
    }
}
