//! T11.133.9 acceptance tests: evidence diff/impact/counterfactual queries,
//! coverage grouping/opportunities and mathematical evidence portability.
//! Native Rust only; no Python invoked, no network.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

use tekmerion::tools::estimator::{ProfileStore, Sample};
use tekmerion::tools::json::{self, Json};
use tekmerion::tools::schema_validate;
use tekmerion::tools::sha256;

static COUNTER: AtomicU64 = AtomicU64::new(0);

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn bin() -> &'static str {
    env!("CARGO_BIN_EXE_tekmerion")
}

fn temp_dir(label: &str) -> PathBuf {
    let serial = COUNTER.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!(
        "tekmerion-t11-133-9-{label}-{}-{}-{}",
        std::process::id(),
        tekmerion::tools::proc::now_unix_ms(),
        serial
    ));
    fs::create_dir_all(&dir).expect("create temp dir");
    dir
}

struct Output {
    code: i32,
    stdout: String,
    stderr: String,
}

fn run_in(cwd: &Path, args: &[&str]) -> Output {
    let mut command = Command::new(bin());
    command.current_dir(cwd).args(args);
    let output = command.output().expect("run tekmerion");
    Output {
        code: output.status.code().unwrap_or(-1),
        stdout: String::from_utf8_lossy(&output.stdout).into_owned(),
        stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
    }
}

fn run(args: &[&str]) -> Output {
    run_in(&repo_root(), args)
}

fn parse_json(text: &str) -> Json {
    json::parse(text.trim().as_bytes()).unwrap_or_else(|error| {
        panic!("expected JSON: {error}\n{text}");
    })
}

fn validate_schema(relative: &str, value: &Json) {
    let path = repo_root().join(relative);
    schema_validate::validate_file(&path, value).unwrap_or_else(|errors| {
        panic!(
            "{relative} validation failed: {errors:?}\n{}",
            json::encode(value)
        )
    });
}

fn string_field<'a>(value: &'a Json, key: &str) -> Option<&'a str> {
    value.get(key).and_then(Json::as_str)
}

fn bool_field(value: &Json, key: &str) -> Option<bool> {
    value.get(key).and_then(Json::as_bool)
}

/// Live bound-derivation blocked-obligation count from the committed frontier
/// report (283/615 ledger derived; not a duplicated literal).
fn frontier_blocked() -> u64 {
    let frontier = json::parse(
        &fs::read(repo_root().join("research/axis-a/coverage-frontier.json"))
            .expect("coverage-frontier.json"),
    )
    .expect("coverage-frontier.json parses");
    frontier
        .get("capability_dependency_graph")
        .and_then(|graph| graph.get("capability_nodes"))
        .and_then(Json::as_array)
        .unwrap()
        .iter()
        .find(|node| string_field(node, "id") == Some("bound_derivation"))
        .and_then(|node| u64_field(node, "direct_blocked_obligations"))
        .expect("coverage-frontier bound_derivation direct_blocked_obligations")
}

fn u64_field(value: &Json, key: &str) -> Option<u64> {
    value.get(key).and_then(Json::as_u64)
}

fn number_field(value: &Json, key: &str) -> Option<f64> {
    value.get(key).and_then(Json::as_f64)
}

fn git(fixture: &Path, args: &[&str]) {
    let status = Command::new("git")
        .arg("--no-optional-locks")
        .arg("-C")
        .arg(fixture)
        .args(args)
        .status()
        .expect("run git");
    assert!(status.success(), "git {:?} failed", args);
}

fn write_fixture(path: &Path, text: &str) {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).unwrap();
    }
    fs::write(path, text).unwrap();
}

fn sample(duration_ms: f64, input_bytes: u64, success: bool, recorded: u64) -> Sample {
    Sample {
        duration_ms,
        input_bytes,
        success,
        error_code: if success {
            None
        } else {
            Some("refused".to_string())
        },
        recorded_unix_ms: recorded,
        predicted_ms: None,
        peak_memory_bytes: Some(4_000_000),
        phase_durations_ms: BTreeMap::new(),
        dependency_durations_ms: BTreeMap::new(),
        cache_hits: None,
        cache_misses: None,
    }
}

fn clean_diff_git_fixture() -> PathBuf {
    let fixture = temp_dir("diff-clean");
    let cert_bytes = fs::read(repo_root().join("tests/fixtures/native/add_comm_8.cert")).unwrap();
    fs::create_dir_all(fixture.join("tests/fixtures/native")).unwrap();
    fs::write(
        fixture.join("tests/fixtures/native/demo_a.cert"),
        &cert_bytes,
    )
    .unwrap();
    let cert_b = fs::read(repo_root().join("tests/fixtures/native/sub_add_64.cert")).unwrap();
    fs::write(fixture.join("tests/fixtures/native/demo_b.cert"), &cert_b).unwrap();
    write_fixture(
        &fixture.join("research/axis-a/coverage.csv"),
        "\"task\",\"arch\",\"op\",\"family\",\"status\",\"solver\",\"provenance\",\"construction\"\n\
         \"arm.bignum_add.BIGNUM_ADD_CORRECT\",\"arm\",\"add\",\"\",\"official_accepted\",\"solver-free\",\"structural\",\"generated:a\"\n\
         \"arm.bignum_double.BIGNUM_DOUBLE_CORRECT\",\"arm\",\"double\",\"\",\"unsupported\",\"\",\"\",\"\"\n",
    );
    write_fixture(
        &fixture.join("research/axis-a/coverage-summary.json"),
        "{\"total\":2,\"official_accepted\":1,\"unsupported\":1}\n",
    );
    write_fixture(
        &fixture.join("research/axis-a/capability-dependency-graph.json"),
        "{\"edges\":[{\"from\":\"semantic_decoding\",\"to\":\"arithmetic_recognition\"}]}\n",
    );
    write_fixture(
        &fixture.join("research/assumptions.json"),
        "{\"entries\":[{\"id\":\"A1\",\"class\":\"mathematical\",\"meaning\":\"m1\",\"provenance\":\"p1\",\"scope\":\"s1\",\"justification\":\"j1\",\"invalidation\":\"i1\"}]}\n",
    );
    write_fixture(
        &fixture.join("research/evidence/stable/MANIFEST.json"),
        "{\"schema\":\"tekmerion.evidence-bundle/1\",\"task\":\"arm.bignum_add.BIGNUM_ADD_CORRECT\",\"files\":[]}\n",
    );
    write_fixture(
        &fixture.join("research/evidence/demo/MANIFEST.json"),
        "{\"schema\":\"tekmerion.evidence-bundle/1\",\"task\":\"arm.bignum_double.BIGNUM_DOUBLE_CORRECT\",\"files\":[{\"name\":\"README.md\",\"sha256\":\"0000000000000000000000000000000000000000000000000000000000000000\",\"bytes\":3}]}\n",
    );
    write_fixture(&fixture.join("research/evidence/demo/README.md"), "old");
    write_fixture(
        &fixture.join("research/failures/events/ev.json"),
        "{\"record_class\":\"observation\",\"cost\":{\"memory_bytes\":100}}\n",
    );
    git(&fixture, &["init", "-q"]);
    git(&fixture, &["add", "-A"]);
    git(
        &fixture,
        &[
            "-c",
            "user.name=Test",
            "-c",
            "user.email=test@example.com",
            "-c",
            "commit.gpgsign=false",
            "-c",
            "core.hooksPath=/dev/null",
            "commit",
            "--no-verify",
            "-q",
            "-m",
            "fixture",
        ],
    );
    fixture
}

#[test]
fn t11_133_9_diff_against_head_working_tree_no_diff_and_fail_closed() {
    // Use an isolated committed fixture repository so the check is about the
    // diff tool's clean-tree behaviour, not about whether the developer tree
    // has uncommitted work in progress.
    let fixture = clean_diff_git_fixture();
    let fixture_s = fixture.to_str().unwrap().to_string();
    let run_diff = |args: &[&str]| -> Output {
        let mut full: Vec<&str> = vec!["--repo", fixture_s.as_str()];
        full.extend_from_slice(args);
        run(&full)
    };
    let first = run_diff(&["diff", "--against", "HEAD", "--json"]);
    assert_eq!(first.code, 0, "stderr: {}", first.stderr);
    let doc = parse_json(&first.stdout);
    validate_schema("schemas/tekmerion.evidence-diff.v1.json", &doc);
    assert_eq!(
        string_field(&doc, "schema"),
        Some("tekmerion.evidence-diff/1")
    );
    assert_eq!(bool_field(&doc, "read_only"), Some(true));
    assert_eq!(bool_field(&doc, "no_changes"), Some(true));
    assert_eq!(
        u64_field(doc.get("changed_paths").unwrap(), "total"),
        Some(0)
    );
    let unaffected = doc.get("unaffected").unwrap();
    assert!(u64_field(unaffected, "count").unwrap_or(0) >= 4);
    assert!(u64_field(unaffected.get("certificates").unwrap(), "count").unwrap_or(0) >= 2);
    assert_eq!(
        bool_field(doc.get("estimated_reverification").unwrap(), "available"),
        Some(false)
    );
    assert!(
        string_field(doc.get("estimated_reverification").unwrap(), "reason")
            .is_some_and(|reason| !reason.is_empty())
    );
    assert_eq!(
        bool_field(doc.get("memory_regressions").unwrap(), "available"),
        Some(false)
    );
    assert_ne!(
        doc.get("authority")
            .and_then(|a| bool_field(a, "python_invoked")),
        Some(true)
    );

    // Deterministic repeated output.
    let second = run_diff(&["diff", "--against", "HEAD", "--json"]);
    assert_eq!(first.code, second.code);
    assert_eq!(first.stdout, second.stdout);

    // Human output stays bounded and descriptive.
    let human = run_diff(&["diff", "--against", "HEAD", "--format", "human"]);
    assert_eq!(human.code, 0, "stderr: {}", human.stderr);
    assert!(human.stdout.contains("evidence diff against HEAD"));

    // Token controls: --summary, --fields, --max-output-bytes.
    let summary = run_diff(&["diff", "--against", "HEAD", "--json", "--summary"]);
    assert_eq!(summary.code, 0, "stderr: {}", summary.stderr);
    assert!(summary.stdout.len() < first.stdout.len());
    let fields = run_diff(&[
        "diff",
        "--against",
        "HEAD",
        "--json",
        "--fields",
        "no_changes,resolved_ref",
    ]);
    assert_eq!(fields.code, 0, "stderr: {}", fields.stderr);
    let fields_doc = parse_json(&fields.stdout);
    assert_eq!(bool_field(&fields_doc, "no_changes"), Some(true));
    assert!(fields_doc.get("resolved_ref").is_some());
    assert!(fields_doc.get("new_obligations").is_none());
    let bad_fields = run_diff(&[
        "diff",
        "--against",
        "HEAD",
        "--json",
        "--fields",
        "not_a_field",
    ]);
    assert_eq!(bad_fields.code, 2);
    let bounded = run_diff(&[
        "diff",
        "--against",
        "HEAD",
        "--json",
        "--max-output-bytes",
        "512",
    ]);
    assert_eq!(bounded.code, 0, "stderr: {}", bounded.stderr);
    let bounded_doc = parse_json(&bounded.stdout);
    assert_eq!(bool_field(&bounded_doc, "truncated"), Some(true));

    // Unknown ref fails closed (not-found, exit 3).
    let unknown = run_diff(&["diff", "--against", "no-such-ref-xyz", "--json"]);
    assert_eq!(unknown.code, 3);
    assert_eq!(
        string_field(&parse_json(&unknown.stdout), "code"),
        Some("not-found")
    );

    // Non-git directory fails closed (refused, exit 5).
    let empty = temp_dir("non-git");
    let non_git = run(&[
        "--repo",
        empty.to_str().unwrap(),
        "diff",
        "--against",
        "HEAD",
        "--json",
    ]);
    assert_eq!(non_git.code, 5, "stdout: {}", non_git.stdout);
    let err = parse_json(&non_git.stdout);
    assert_eq!(string_field(&err, "code"), Some("refused"));
    let _ = fs::remove_dir_all(&empty);
    let _ = fs::remove_dir_all(&fixture);
}

#[test]
fn t11_133_9_diff_synthetic_git_fixture_reports_real_changes_and_estimate() {
    let fixture = temp_dir("git-fixture");
    let state = temp_dir("git-fixture-state");
    let cert_bytes = fs::read(repo_root().join("tests/fixtures/native/add_comm_8.cert")).unwrap();
    fs::create_dir_all(fixture.join("tests/fixtures/native")).unwrap();
    fs::write(fixture.join("tests/fixtures/native/demo.cert"), &cert_bytes).unwrap();
    write_fixture(
        &fixture.join("research/axis-a/coverage.csv"),
        "\"task\",\"arch\",\"op\",\"family\",\"status\",\"solver\",\"provenance\",\"construction\"\n\
         \"arm.bignum_add.BIGNUM_ADD_CORRECT\",\"arm\",\"add\",\"\",\"official_accepted\",\"solver-free\",\"structural\",\"generated:a\"\n\
         \"arm.bignum_double.BIGNUM_DOUBLE_CORRECT\",\"arm\",\"double\",\"\",\"unsupported\",\"\",\"\",\"\"\n",
    );
    write_fixture(
        &fixture.join("research/axis-a/coverage-summary.json"),
        "{\"total\":2,\"official_accepted\":1,\"unsupported\":1}\n",
    );
    write_fixture(
        &fixture.join("research/axis-a/capability-dependency-graph.json"),
        "{\"edges\":[{\"from\":\"semantic_decoding\",\"to\":\"arithmetic_recognition\"}]}\n",
    );
    write_fixture(
        &fixture.join("research/assumptions.json"),
        "{\"entries\":[{\"id\":\"A1\",\"class\":\"mathematical\",\"meaning\":\"m1\",\"provenance\":\"p1\",\"scope\":\"s1\",\"justification\":\"j1\",\"invalidation\":\"i1\"}]}\n",
    );
    write_fixture(
        &fixture.join("research/evidence/stable/MANIFEST.json"),
        "{\"schema\":\"tekmerion.evidence-bundle/1\",\"task\":\"arm.bignum_add.BIGNUM_ADD_CORRECT\",\"files\":[]}\n",
    );
    write_fixture(
        &fixture.join("research/evidence/demo/MANIFEST.json"),
        "{\"schema\":\"tekmerion.evidence-bundle/1\",\"task\":\"arm.bignum_double.BIGNUM_DOUBLE_CORRECT\",\"files\":[{\"name\":\"README.md\",\"sha256\":\"0000000000000000000000000000000000000000000000000000000000000000\",\"bytes\":3}]}\n",
    );
    write_fixture(&fixture.join("research/evidence/demo/README.md"), "old");
    write_fixture(
        &fixture.join("research/failures/events/ev.json"),
        "{\"record_class\":\"observation\",\"cost\":{\"memory_bytes\":100}}\n",
    );
    git(&fixture, &["init", "-q"]);
    git(&fixture, &["add", "-A"]);
    git(
        &fixture,
        &[
            "-c",
            "user.name=Test",
            "-c",
            "user.email=test@example.com",
            "-c",
            "commit.gpgsign=false",
            "-c",
            "core.hooksPath=/dev/null",
            "commit",
            "--no-verify",
            "-q",
            "-m",
            "fixture",
        ],
    );

    // Workspace changes against the committed fixture state.
    let mut grown = cert_bytes.clone();
    grown.extend_from_slice(b"// synthetic regression padding\n");
    fs::write(fixture.join("tests/fixtures/native/demo.cert"), &grown).unwrap();
    write_fixture(
        &fixture.join("research/axis-a/coverage.csv"),
        "\"task\",\"arch\",\"op\",\"family\",\"status\",\"solver\",\"provenance\",\"construction\"\n\
         \"arm.bignum_add.BIGNUM_ADD_CORRECT\",\"arm\",\"add\",\"\",\"official_accepted\",\"solver-free\",\"structural\",\"generated:a\"\n\
         \"arm.bignum_double.BIGNUM_DOUBLE_CORRECT\",\"arm\",\"double\",\"\",\"unsupported\",\"\",\"\",\"generated:b\"\n\
         \"arm.bignum_neg.BIGNUM_NEG_CORRECT\",\"arm\",\"neg\",\"\",\"unsupported\",\"\",\"\",\"\"\n",
    );
    write_fixture(
        &fixture.join("research/axis-a/capability-dependency-graph.json"),
        "{\"edges\":[{\"from\":\"semantic_decoding\",\"to\":\"arithmetic_recognition\"},{\"from\":\"arithmetic_recognition\",\"to\":\"bound_derivation\"}]}\n",
    );
    write_fixture(
        &fixture.join("research/assumptions.json"),
        "{\"entries\":[{\"id\":\"A1\",\"class\":\"mathematical\",\"meaning\":\"m1\",\"provenance\":\"p1\",\"scope\":\"s1\",\"justification\":\"j1\",\"invalidation\":\"i1\"},{\"id\":\"A2\",\"class\":\"implementation\",\"meaning\":\"m2\",\"provenance\":\"p2\",\"scope\":\"s2\",\"justification\":\"j2\",\"invalidation\":\"i2\"}]}\n",
    );
    write_fixture(&fixture.join("research/evidence/demo/README.md"), "new");
    write_fixture(
        &fixture.join("research/failures/events/ev.json"),
        "{\"record_class\":\"observation\",\"cost\":{\"memory_bytes\":200}}\n",
    );

    // A real local profile store makes the re-verification estimate derived.
    fs::create_dir_all(&state).unwrap();
    let mut profiles = ProfileStore::default();
    profiles.record_outcome(
        "verify",
        "certificate",
        sample(100.0, grown.len() as u64, true, 1),
    );
    profiles.record_outcome(
        "verify",
        "certificate",
        sample(120.0, grown.len() as u64, true, 2),
    );
    profiles.save(&state.join("profiles.json")).unwrap();

    let args = [
        "--repo",
        fixture.to_str().unwrap(),
        "--state-dir",
        state.to_str().unwrap(),
        "diff",
        "--against",
        "HEAD",
        "--json",
    ];
    let out = run(&args);
    assert_eq!(out.code, 0, "stderr: {}", out.stderr);
    let doc = parse_json(&out.stdout);
    validate_schema("schemas/tekmerion.evidence-diff.v1.json", &doc);
    assert_eq!(bool_field(&doc, "no_changes"), Some(false));
    assert_eq!(
        u64_field(doc.get("invalidated_certificates").unwrap(), "count"),
        Some(1)
    );
    assert_eq!(
        string_field(
            doc.get("invalidated_certificates")
                .unwrap()
                .get("items")
                .and_then(Json::as_array)
                .unwrap()
                .first()
                .unwrap(),
            "path"
        ),
        Some("tests/fixtures/native/demo.cert")
    );
    assert_eq!(
        u64_field(doc.get("certificate_size_regressions").unwrap(), "count"),
        Some(1)
    );
    assert_eq!(
        u64_field(doc.get("memory_regressions").unwrap(), "count"),
        Some(1)
    );
    let memory_item = doc
        .get("memory_regressions")
        .unwrap()
        .get("items")
        .and_then(Json::as_array)
        .unwrap()
        .first()
        .unwrap();
    assert_eq!(
        string_field(memory_item, "field"),
        Some("cost.memory_bytes")
    );
    assert_eq!(u64_field(memory_item, "before_bytes"), Some(100));
    assert_eq!(u64_field(memory_item, "after_bytes"), Some(200));

    let new_obligations = doc.get("new_obligations").unwrap();
    assert_eq!(bool_field(new_obligations, "available"), Some(true));
    assert_eq!(u64_field(new_obligations, "count"), Some(1));
    assert_eq!(
        string_field(
            new_obligations
                .get("items")
                .and_then(Json::as_array)
                .unwrap()
                .first()
                .unwrap(),
            "task"
        ),
        Some("arm.bignum_neg.BIGNUM_NEG_CORRECT")
    );
    let proof = doc.get("proof_construction_changes").unwrap();
    assert_eq!(bool_field(proof, "available"), Some(true));
    assert!(u64_field(proof, "count").unwrap_or(0) >= 1);
    let deps = doc.get("dependency_changes").unwrap();
    assert_eq!(bool_field(deps, "available"), Some(true));
    assert!(u64_field(deps, "count").unwrap_or(0) >= 1);
    let assumptions = doc.get("new_assumptions").unwrap();
    assert_eq!(bool_field(assumptions, "available"), Some(true));
    assert_eq!(u64_field(assumptions, "count"), Some(1));
    assert_eq!(
        string_field(
            assumptions
                .get("items")
                .and_then(Json::as_array)
                .unwrap()
                .first()
                .unwrap(),
            "id"
        ),
        Some("A2")
    );
    let estimate = doc.get("estimated_reverification").unwrap();
    assert_eq!(bool_field(estimate, "available"), Some(true));
    assert!(number_field(estimate, "lower_ms").unwrap() > 0.0);
    assert!(
        number_field(estimate, "upper_ms").unwrap() >= number_field(estimate, "lower_ms").unwrap()
    );
    assert_eq!(u64_field(estimate, "count"), Some(1));
    assert!(u64_field(doc.get("recheck_required").unwrap(), "count").unwrap_or(0) >= 2);
    assert!(u64_field(doc.get("unaffected").unwrap(), "count").unwrap_or(0) >= 1);

    // Deterministic repeated comparison.
    let out2 = run(&args);
    assert_eq!(out.code, out2.code);
    assert_eq!(out.stdout, out2.stdout);

    // --artifact-ref writes a content-addressed artifact once state is given.
    let artifact = run(&[
        "--repo",
        fixture.to_str().unwrap(),
        "--state-dir",
        state.to_str().unwrap(),
        "diff",
        "--against",
        "HEAD",
        "--json",
        "--artifact-ref",
    ]);
    assert_eq!(artifact.code, 0, "stderr: {}", artifact.stderr);
    let artifact_doc = parse_json(&artifact.stdout);
    validate_schema("schemas/tekmerion.evidence-diff.v1.json", &artifact_doc);
    let refs = artifact_doc
        .get("artifact_refs")
        .and_then(Json::as_array)
        .expect("artifact_refs");
    assert!(!refs.is_empty());

    let _ = fs::remove_dir_all(&fixture);
    let _ = fs::remove_dir_all(&state);
}

#[test]
fn t11_133_9_impact_reports_established_and_predicted_consequences() {
    // Established dependency lookup over a real capability.
    let cap = run(&["impact", "bound_derivation", "--json"]);
    assert_eq!(cap.code, 0, "stderr: {}", cap.stderr);
    let doc = parse_json(&cap.stdout);
    validate_schema("schemas/tekmerion.evidence-impact.v1.json", &doc);
    assert_eq!(
        string_field(&doc, "schema"),
        Some("tekmerion.evidence-impact/1")
    );
    assert_eq!(
        string_field(doc.get("artifact").unwrap(), "kind"),
        Some("capability")
    );
    assert_eq!(bool_field(&doc, "optimality_claimed"), Some(false));
    let established = doc.get("established_dependencies").unwrap();
    assert_eq!(bool_field(established, "available"), Some(true));
    assert_eq!(string_field(established, "label"), Some("established"));
    assert!(u64_field(established, "count").unwrap_or(0) >= 2);
    let predicted = doc.get("predicted_consequences").unwrap();
    assert_eq!(bool_field(predicted, "available"), Some(true));
    assert_eq!(string_field(predicted, "label"), Some("predicted"));
    assert!(u64_field(predicted, "count").unwrap_or(0) >= 1);
    assert_eq!(
        string_field(doc.get("label_legend").unwrap(), "optimality_claimed"),
        None
    );
    assert_eq!(
        bool_field(doc.get("label_legend").unwrap(), "optimality_claimed"),
        Some(false)
    );
    let tasks = doc.get("dependents").unwrap().get("tasks").unwrap();
    assert_eq!(u64_field(tasks, "count"), Some(frontier_blocked()));
    assert_eq!(string_field(tasks, "label"), Some("predicted"));
    assert_eq!(
        bool_field(doc.get("additional_relationships").unwrap(), "available"),
        Some(true)
    );
    assert_eq!(
        bool_field(doc.get("recheck_required").unwrap(), "available"),
        Some(true)
    );
    // Deterministic.
    let cap2 = run(&["impact", "bound_derivation", "--json"]);
    assert_eq!(cap.code, cap2.code);
    assert_eq!(cap.stdout, cap2.stdout);

    // Bounded token controls.
    let summary = run(&["impact", "bound_derivation", "--json", "--summary"]);
    assert_eq!(summary.code, 0, "stderr: {}", summary.stderr);
    assert!(summary.stdout.len() < cap.stdout.len());
    let bounded = run(&[
        "impact",
        "bound_derivation",
        "--json",
        "--max-output-bytes",
        "1024",
    ]);
    assert_eq!(bounded.code, 0, "stderr: {}", bounded.stderr);
    assert_eq!(
        bool_field(&parse_json(&bounded.stdout), "truncated"),
        Some(true)
    );
    let fields = run(&[
        "impact",
        "bound_derivation",
        "--json",
        "--fields",
        "artifact,established_dependencies,unavailable",
    ]);
    assert_eq!(fields.code, 0, "stderr: {}", fields.stderr);
    let fields_doc = parse_json(&fields.stdout);
    assert!(fields_doc.get("artifact").is_some());
    assert!(fields_doc.get("established_dependencies").is_some());

    // Assumption/input change: an evidence artifact with a real dependent claim.
    let bundle = run(&[
        "impact",
        "research/evidence/x86.bignum_madd/MANIFEST.json",
        "--json",
    ]);
    assert_eq!(bundle.code, 0, "stderr: {}", bundle.stderr);
    let bundle_doc = parse_json(&bundle.stdout);
    validate_schema("schemas/tekmerion.evidence-impact.v1.json", &bundle_doc);
    assert_eq!(
        string_field(bundle_doc.get("artifact").unwrap(), "kind"),
        Some("evidence-bundle")
    );
    assert!(
        u64_field(
            bundle_doc.get("dependents").unwrap().get("claims").unwrap(),
            "count"
        )
        .unwrap_or(0)
            >= 1
    );
    assert!(u64_field(bundle_doc.get("invalid_if_changed").unwrap(), "count").unwrap_or(0) >= 2);
    assert!(u64_field(bundle_doc.get("reusable_evidence").unwrap(), "count").unwrap_or(0) >= 6);
    assert_eq!(
        bool_field(bundle_doc.get("reusable_evidence").unwrap(), "available"),
        Some(true)
    );
    assert_eq!(
        string_field(bundle_doc.get("reusable_evidence").unwrap(), "label"),
        Some("established")
    );
    assert!(u64_field(bundle_doc.get("recheck_required").unwrap(), "count").unwrap_or(0) >= 2);

    // Assumption artifact: explicit assumption record and honest unknown impact.
    let assumption = run(&["impact", "A1", "--json"]);
    assert_eq!(assumption.code, 0, "stderr: {}", assumption.stderr);
    let assumption_doc = parse_json(&assumption.stdout);
    validate_schema("schemas/tekmerion.evidence-impact.v1.json", &assumption_doc);
    assert_eq!(
        string_field(assumption_doc.get("artifact").unwrap(), "kind"),
        Some("assumption")
    );
    assert_eq!(
        bool_field(assumption_doc.get("assumptions").unwrap(), "available"),
        Some(true)
    );
    assert!(u64_field(assumption_doc.get("assumptions").unwrap(), "count").unwrap_or(0) >= 1);

    // Claim artifact: role digests and target task.
    let claim = run(&[
        "impact",
        "research/assessments/claims/x86-bignum-madd-checked.claim.json",
        "--json",
    ]);
    assert_eq!(claim.code, 0, "stderr: {}", claim.stderr);
    let claim_doc = parse_json(&claim.stdout);
    validate_schema("schemas/tekmerion.evidence-impact.v1.json", &claim_doc);
    assert_eq!(
        string_field(claim_doc.get("artifact").unwrap(), "kind"),
        Some("claim")
    );
    assert!(
        u64_field(claim_doc.get("established_dependencies").unwrap(), "count").unwrap_or(0) >= 3
    );

    // Unknown artifact fails closed.
    let unknown = run(&["impact", "no-such-artifact-xyz", "--json"]);
    assert_eq!(unknown.code, 3);
    assert_eq!(
        string_field(&parse_json(&unknown.stdout), "code"),
        Some("not-found")
    );

    // Missing/unavailable graph: capability resolves from the declared static
    // vocabulary, but frontier-dependent sections report available=false.
    let empty = temp_dir("impact-empty");
    let missing = run(&[
        "--repo",
        empty.to_str().unwrap(),
        "impact",
        "bound_derivation",
        "--json",
    ]);
    assert_eq!(missing.code, 0, "stderr: {}", missing.stderr);
    let missing_doc = parse_json(&missing.stdout);
    validate_schema("schemas/tekmerion.evidence-impact.v1.json", &missing_doc);
    assert_eq!(
        bool_field(
            missing_doc.get("predicted_consequences").unwrap(),
            "available"
        ),
        Some(false)
    );
    assert!(string_field(missing_doc.get("predicted_consequences").unwrap(), "reason").is_some());
    let unavailable = missing_doc
        .get("unavailable")
        .and_then(Json::as_array)
        .unwrap();
    assert!(!unavailable.is_empty());
    let _ = fs::remove_dir_all(&empty);
}

#[test]
fn t11_133_9_coverage_grouping_and_opportunities_are_real_deterministic_and_bounded() {
    // Arithmetic-family grouping.
    let af = run(&["coverage", "--group-by", "arithmetic-family", "--json"]);
    assert_eq!(af.code, 0, "stderr: {}", af.stderr);
    let af_doc = parse_json(&af.stdout);
    validate_schema("schemas/tekmerion.coverage-dashboard.v1.json", &af_doc);
    assert_eq!(string_field(&af_doc, "group_by"), Some("arithmetic-family"));
    let grouping = af_doc.get("grouping").unwrap();
    assert_eq!(bool_field(grouping, "available"), Some(true));
    assert_eq!(u64_field(grouping, "matched"), Some(898));
    assert_eq!(u64_field(grouping, "unclassified_rows"), Some(0));
    assert_eq!(u64_field(grouping, "total_groups"), Some(47));
    let groups = af_doc.get("groups").and_then(Json::as_array).unwrap();
    let sum: u64 = groups
        .iter()
        .map(|group| u64_field(group, "count").unwrap_or(0))
        .sum();
    assert_eq!(sum, 898);
    let mod_group = groups
        .iter()
        .find(|group| string_field(group, "name") == Some("bignum/mod"))
        .expect("bignum/mod group");
    assert_eq!(u64_field(mod_group, "count"), Some(75));
    assert!(mod_group.get("family_metadata").is_some());
    // Deterministic repeated output.
    let af2 = run(&["coverage", "--group-by", "arithmetic-family", "--json"]);
    assert_eq!(af.code, af2.code);
    assert_eq!(af.stdout, af2.stdout);

    // Obstruction grouping uses committed classifications and ungrouped reason.
    let obs = run(&["coverage", "--group-by", "obstruction", "--json"]);
    assert_eq!(obs.code, 0, "stderr: {}", obs.stderr);
    let obs_doc = parse_json(&obs.stdout);
    validate_schema("schemas/tekmerion.coverage-dashboard.v1.json", &obs_doc);
    let obs_grouping = obs_doc.get("grouping").unwrap();
    assert_eq!(bool_field(obs_grouping, "available"), Some(true));
    let classified = u64_field(obs_grouping, "classified_rows").unwrap_or(0);
    let ungrouped = u64_field(obs_grouping, "ungrouped_rows").unwrap_or(0);
    assert!(classified > 0);
    assert_eq!(classified + ungrouped, 898);
    let obs_groups = obs_doc.get("groups").and_then(Json::as_array).unwrap();
    let mut names: Vec<&str> = obs_groups
        .iter()
        .filter_map(|group| string_field(group, "name"))
        .collect();
    let before = names.len();
    names.sort();
    names.dedup();
    assert_eq!(
        before,
        names.len(),
        "obstruction group names must be unique"
    );
    let ungrouped_group = obs_groups
        .iter()
        .find(|group| string_field(group, "name") == Some("(ungrouped)"))
        .expect("ungrouped group");
    assert_eq!(string_field(ungrouped_group, "label"), Some("unknown"));
    assert!(u64_field(ungrouped_group, "count").unwrap_or(0) > 0);
    let obs2 = run(&["coverage", "--group-by", "obstruction", "--json"]);
    assert_eq!(obs.stdout, obs2.stdout);

    // No fabricated obstruction data when the committed classification sources
    // are absent: explicit unavailable with an ungrouped bucket and reason.
    let fake = temp_dir("coverage-obstruction-missing");
    write_fixture(
        &fake.join("research/axis-a/coverage.csv"),
        "\"task\",\"arch\",\"op\",\"family\",\"status\",\"solver\",\"provenance\",\"construction\"\n\
         \"arm.bignum_add.BIGNUM_ADD_CORRECT\",\"arm\",\"add\",\"\",\"official_accepted\",\"solver-free\",\"structural\",\"generated:a\"\n\
         \"arm.bignum_double.BIGNUM_DOUBLE_CORRECT\",\"arm\",\"double\",\"\",\"unsupported\",\"\",\"\",\"\"\n",
    );
    write_fixture(
        &fake.join("research/axis-a/coverage-summary.json"),
        "{\"total\":2,\"official_accepted\":1,\"unsupported\":1}\n",
    );
    let missing = run(&[
        "--repo",
        fake.to_str().unwrap(),
        "coverage",
        "--group-by",
        "obstruction",
        "--no-leverage",
        "--json",
    ]);
    assert_eq!(missing.code, 0, "stderr: {}", missing.stderr);
    let missing_doc = parse_json(&missing.stdout);
    validate_schema("schemas/tekmerion.coverage-dashboard.v1.json", &missing_doc);
    let missing_grouping = missing_doc.get("grouping").unwrap();
    assert_eq!(bool_field(missing_grouping, "available"), Some(false));
    assert!(string_field(missing_grouping, "reason").is_some());
    assert_eq!(u64_field(missing_grouping, "classified_rows"), Some(0));
    assert_eq!(u64_field(missing_grouping, "ungrouped_rows"), Some(2));
    let missing_groups = missing_doc.get("groups").and_then(Json::as_array).unwrap();
    assert_eq!(missing_groups.len(), 1);
    assert_eq!(
        string_field(&missing_groups[0], "name"),
        Some("(ungrouped)")
    );
    assert_eq!(string_field(&missing_groups[0], "label"), Some("unknown"));
    let _ = fs::remove_dir_all(&fake);

    // Ranked opportunities with real counts and explicit caveats.
    let opp = run(&["coverage", "--opportunities", "--json"]);
    assert_eq!(opp.code, 0, "stderr: {}", opp.stderr);
    let opp_doc = parse_json(&opp.stdout);
    validate_schema("schemas/tekmerion.coverage-dashboard.v1.json", &opp_doc);
    let opportunities = opp_doc.get("opportunities").unwrap();
    assert_eq!(bool_field(opportunities, "available"), Some(true));
    assert_eq!(u64_field(opportunities, "count"), Some(9));
    let caveats = opportunities.get("caveats").unwrap();
    assert_eq!(bool_field(caveats, "opportunities_may_overlap"), Some(true));
    assert_eq!(
        bool_field(caveats, "does_not_guarantee_proof_closure"),
        Some(true)
    );
    assert_eq!(bool_field(caveats, "optimality_claimed"), Some(false));
    let items = opportunities.get("items").and_then(Json::as_array).unwrap();
    assert_eq!(items.len(), 9);
    assert_eq!(
        string_field(&items[0], "capability"),
        Some("bound_derivation")
    );
    assert_eq!(
        u64_field(&items[0], "direct_blocked_obligations"),
        Some(frontier_blocked())
    );
    let second = run(&["coverage", "--opportunities", "--json"]);
    assert_eq!(opp.stdout, second.stdout);
    let human = run(&["coverage", "--opportunities"]);
    assert_eq!(human.code, 0, "stderr: {}", human.stderr);
    assert!(human
        .stdout
        .contains("does_not_guarantee_proof_closure=true"));

    // Compatibility with pagination, --summary, --fields and --artifact-ref.
    let state = temp_dir("coverage-artifact");
    let compat = run(&[
        "coverage",
        "--group-by",
        "arithmetic-family",
        "--opportunities",
        "--rows",
        "--limit",
        "2",
        "--artifact-ref",
        "--json",
        "--state-dir",
        state.to_str().unwrap(),
    ]);
    assert_eq!(compat.code, 0, "stderr: {}", compat.stderr);
    let compat_doc = parse_json(&compat.stdout);
    validate_schema("schemas/tekmerion.coverage-dashboard.v1.json", &compat_doc);
    assert!(compat_doc.get("rows").is_none());
    assert_eq!(
        u64_field(compat_doc.get("pagination").unwrap(), "returned"),
        Some(2)
    );
    assert!(compat_doc.get("groups").is_some());
    assert!(compat_doc.get("opportunities").is_some());
    let refs = compat_doc
        .get("artifact_refs")
        .and_then(Json::as_array)
        .expect("artifact_refs");
    assert!(refs
        .iter()
        .any(|item| string_field(item, "kind") == Some("coverage_rows")));
    let summary = run(&[
        "coverage",
        "--group-by",
        "arithmetic-family",
        "--opportunities",
        "--json",
        "--summary",
    ]);
    assert_eq!(summary.code, 0, "stderr: {}", summary.stderr);
    assert!(
        summary.stdout.len()
            < af_doc
                .get("groups")
                .map(json::encode)
                .map(|s| s.len())
                .unwrap_or(0)
                + opp.stdout.len()
    );
    let bad_group = run(&["coverage", "--group-by", "nonsense", "--json"]);
    assert_eq!(bad_group.code, 2);
    let _ = fs::remove_dir_all(&state);
}

#[test]
fn t11_133_9_evidence_export_inspect_and_offline_check_round_trip() {
    let export = run(&[
        "evidence",
        "export",
        "tests/fixtures/native/add_comm_8.cert",
        "--json",
    ]);
    assert_eq!(export.code, 0, "stderr: {}", export.stderr);
    let doc = parse_json(&export.stdout);
    validate_schema("schemas/tekmerion.evidence-portable.v1.json", &doc);
    assert_eq!(string_field(&doc, "kind"), Some("certificate"));
    assert_eq!(
        string_field(&doc, "schema_version"),
        Some("tekmerion-native-cert v1")
    );
    assert_eq!(bool_field(doc.get("integrity").unwrap(), "ok"), Some(true));
    assert_eq!(bool_field(&doc, "verdict_issued"), Some(false));
    assert_eq!(bool_field(&doc, "optimality_claimed"), Some(false));
    let assumptions = doc.get("assumptions").unwrap();
    assert_eq!(bool_field(assumptions, "available"), Some(false));
    assert!(string_field(assumptions, "reason").is_some());
    let recheck = doc.get("recheck").unwrap();
    assert_eq!(bool_field(recheck, "offline_available"), Some(true));
    assert_eq!(bool_field(recheck, "self_contained"), Some(true));
    assert_eq!(bool_field(recheck, "requires_repo_state"), Some(false));
    let payload = doc.get("payload").unwrap();
    assert_eq!(bool_field(payload, "included"), Some(true));
    let payload_data = string_field(payload, "data").expect("payload data");
    assert!(payload_data.starts_with("tekmerion-native-cert v1"));
    assert_eq!(
        string_field(payload, "sha256"),
        string_field(&doc, "sha256")
    );
    let requirements = doc.get("requirements").unwrap();
    assert!(u64_field(requirements, "count").unwrap_or(0) >= 3);
    assert!(doc
        .get("provenance")
        .and_then(|p| string_field(p, "sha256"))
        .is_some());

    // Inspect emits the same portable document without the inline payload.
    let inspect = run(&[
        "evidence",
        "inspect",
        "tests/fixtures/native/add_comm_8.cert",
        "--json",
    ]);
    assert_eq!(inspect.code, 0, "stderr: {}", inspect.stderr);
    let inspect_doc = parse_json(&inspect.stdout);
    validate_schema("schemas/tekmerion.evidence-portable.v1.json", &inspect_doc);
    assert_eq!(
        bool_field(inspect_doc.get("integrity").unwrap(), "ok"),
        Some(true)
    );
    assert_eq!(
        bool_field(inspect_doc.get("payload").unwrap(), "included"),
        Some(false)
    );
    assert_eq!(
        string_field(inspect_doc.get("payload").unwrap(), "stable_reference"),
        string_field(doc.get("payload").unwrap(), "stable_reference")
    );

    // Export -> temp copy -> offline check from an unrelated working directory
    // with a private state directory (no repo session/journal needed).
    let temp = temp_dir("offline-roundtrip");
    let copy = temp.join("portable.cert");
    fs::write(&copy, payload_data.as_bytes()).unwrap();
    assert_eq!(
        sha256::hex(&fs::read(&copy).unwrap()),
        string_field(&doc, "sha256").unwrap()
    );
    let state = temp.join("state");
    let check = run_in(
        &temp,
        &[
            "check",
            copy.to_str().unwrap(),
            "--offline",
            "--format",
            "json",
            "--quiet",
            "--state-dir",
            state.to_str().unwrap(),
        ],
    );
    assert_eq!(check.code, 0, "stderr: {}", check.stderr);
    let report = parse_json(&check.stdout);
    validate_schema("schemas/tekmerion.completion-report.v1.json", &report);
    assert_eq!(string_field(&report, "verdict"), Some("verified"));
    assert_eq!(string_field(&report, "operation"), Some("verify"));
    let notes = report.get("field_notes").unwrap();
    assert!(string_field(notes, "offline").is_some());

    // Tampered payload: integrity fails honestly (no manufactured verdict).
    let original =
        fs::read_to_string(repo_root().join("tests/fixtures/native/add_comm_8.cert")).unwrap();
    let mut tampered = String::new();
    let mut changed = false;
    for line in original.lines() {
        if !changed && line.starts_with("blob cnf ") {
            let parts: Vec<&str> = line.splitn(4, ' ').collect();
            if parts.len() == 4 {
                if let Some((len_text, hex)) = parts[3].split_once(' ') {
                    let mut chars: Vec<char> = hex.chars().collect();
                    if let Some(index) = chars
                        .iter()
                        .enumerate()
                        .skip(5)
                        .find(|(_, ch)| ch.is_ascii_hexdigit())
                        .map(|(index, _)| index)
                    {
                        chars[index] = if chars[index] == '0' { '1' } else { '0' };
                        let flipped: String = chars.into_iter().collect();
                        tampered.push_str(&format!(
                            "{} {} {} {} {}\n",
                            parts[0], parts[1], parts[2], len_text, flipped
                        ));
                        changed = true;
                        continue;
                    }
                }
            }
        }
        tampered.push_str(line);
        tampered.push('\n');
    }
    assert!(changed, "expected to tamper a blob payload");
    let tampered_path = temp.join("tampered.cert");
    fs::write(&tampered_path, tampered.as_bytes()).unwrap();
    let tampered_inspect = run(&[
        "evidence",
        "inspect",
        tampered_path.to_str().unwrap(),
        "--json",
    ]);
    assert_eq!(
        tampered_inspect.code, 0,
        "stderr: {}",
        tampered_inspect.stderr
    );
    let tampered_doc = parse_json(&tampered_inspect.stdout);
    validate_schema("schemas/tekmerion.evidence-portable.v1.json", &tampered_doc);
    assert_eq!(
        bool_field(tampered_doc.get("integrity").unwrap(), "ok"),
        Some(false)
    );
    assert!(string_field(tampered_doc.get("integrity").unwrap(), "reason").is_some());
    assert_eq!(bool_field(&tampered_doc, "verdict_issued"), Some(false));
    let tampered_check = run_in(
        &temp,
        &[
            "check",
            tampered_path.to_str().unwrap(),
            "--offline",
            "--format",
            "json",
            "--quiet",
            "--state-dir",
            state.to_str().unwrap(),
        ],
    );
    assert_ne!(tampered_check.code, 0);
    let tampered_report = parse_json(&tampered_check.stdout);
    assert_ne!(string_field(&tampered_report, "verdict"), Some("verified"));

    // Unknown id fails closed.
    let unknown = run(&["evidence", "inspect", "no-such-certificate-xyz", "--json"]);
    assert_eq!(unknown.code, 3);
    assert_eq!(
        string_field(&parse_json(&unknown.stdout), "code"),
        Some("not-found")
    );
    let unknown_export = run(&["evidence", "export", "no-such-certificate-xyz", "--json"]);
    assert_eq!(unknown_export.code, 3);

    // Unsupported artifact kind fails closed (exit 5).
    let unsupported = run(&[
        "evidence",
        "inspect",
        "research/axis-a/coverage.csv",
        "--json",
    ]);
    assert_eq!(unsupported.code, 5, "stdout: {}", unsupported.stdout);
    assert_eq!(
        string_field(&parse_json(&unsupported.stdout), "code"),
        Some("unsupported")
    );

    // Evidence bundle inspect/export, --summary, --output and --artifact-ref.
    let bundle = run(&[
        "evidence",
        "inspect",
        "research/evidence/x86.bignum_madd/MANIFEST.json",
        "--json",
    ]);
    assert_eq!(bundle.code, 0, "stderr: {}", bundle.stderr);
    let bundle_doc = parse_json(&bundle.stdout);
    validate_schema("schemas/tekmerion.evidence-portable.v1.json", &bundle_doc);
    assert_eq!(string_field(&bundle_doc, "kind"), Some("evidence-bundle"));
    assert_eq!(
        bool_field(bundle_doc.get("integrity").unwrap(), "ok"),
        Some(true)
    );
    assert!(u64_field(bundle_doc.get("dependencies").unwrap(), "count").unwrap_or(0) >= 6);
    assert_eq!(
        bool_field(bundle_doc.get("payload").unwrap(), "included"),
        Some(false)
    );
    let export_summary = run(&[
        "evidence",
        "export",
        "research/evidence/x86.bignum_madd/MANIFEST.json",
        "--json",
        "--summary",
    ]);
    assert_eq!(export_summary.code, 0, "stderr: {}", export_summary.stderr);
    let export_summary_doc = parse_json(&export_summary.stdout);
    validate_schema(
        "schemas/tekmerion.evidence-portable.v1.json",
        &export_summary_doc,
    );
    assert_eq!(
        bool_field(export_summary_doc.get("payload").unwrap(), "included"),
        Some(false)
    );
    let out_path = temp.join("exported.json");
    let output = run(&[
        "evidence",
        "export",
        "tests/fixtures/native/add_comm_8.cert",
        "--json",
        "--output",
        out_path.to_str().unwrap(),
    ]);
    assert_eq!(output.code, 0, "stderr: {}", output.stderr);
    assert!(output.stdout.trim().is_empty());
    let written = parse_json(&fs::read_to_string(&out_path).unwrap());
    validate_schema("schemas/tekmerion.evidence-portable.v1.json", &written);
    let artifact = run(&[
        "evidence",
        "export",
        "tests/fixtures/native/add_comm_8.cert",
        "--json",
        "--artifact-ref",
        "--state-dir",
        state.to_str().unwrap(),
    ]);
    assert_eq!(artifact.code, 0, "stderr: {}", artifact.stderr);
    let artifact_doc = parse_json(&artifact.stdout);
    validate_schema("schemas/tekmerion.evidence-portable.v1.json", &artifact_doc);
    assert_eq!(
        bool_field(artifact_doc.get("payload").unwrap(), "included"),
        Some(false)
    );
    assert!(artifact_doc
        .get("artifact_refs")
        .and_then(Json::as_array)
        .is_some_and(|refs| !refs.is_empty()));

    let _ = fs::remove_dir_all(&temp);
}

#[test]
fn t11_133_9_help_capabilities_completion_and_schemas_expose_new_surface() {
    let capabilities = run(&["capabilities", "--json"]);
    assert_eq!(capabilities.code, 0, "stderr: {}", capabilities.stderr);
    let doc = parse_json(&capabilities.stdout);
    validate_schema("schemas/tekmerion.capabilities-cli.v1.json", &doc);
    validate_schema("schemas/tekmerion.capabilities-result.v1.json", &doc);
    let operations = doc.get("operations").and_then(Json::as_array).unwrap();
    for name in ["impact", "evidence", "coverage", "diff"] {
        assert!(
            operations
                .iter()
                .any(|item| string_field(item, "name") == Some(name)),
            "capabilities missing operation {name}"
        );
    }
    let schemas = doc.get("schemas").and_then(Json::as_array).unwrap();
    for id in [
        "tekmerion.evidence-diff/1",
        "tekmerion.evidence-impact/1",
        "tekmerion.evidence-portable/1",
    ] {
        let item = schemas
            .iter()
            .find(|item| string_field(item, "id") == Some(id))
            .unwrap_or_else(|| panic!("capabilities missing schema {id}"));
        assert_eq!(bool_field(item, "present"), Some(true));
        assert_eq!(bool_field(item, "matches_canonical"), Some(true));
    }

    let help_diff = run(&["help", "diff", "--json"]);
    assert_eq!(help_diff.code, 0, "stderr: {}", help_diff.stderr);
    let help_doc = parse_json(&help_diff.stdout);
    assert!(help_doc
        .get("options")
        .and_then(Json::as_array)
        .unwrap()
        .iter()
        .any(|item| item
            .as_str()
            .is_some_and(|text| text.starts_with("--against"))));
    let help_coverage = run(&["help", "coverage", "--json"]);
    assert_eq!(help_coverage.code, 0);
    let coverage_doc = parse_json(&help_coverage.stdout);
    let options = coverage_doc
        .get("options")
        .and_then(Json::as_array)
        .unwrap();
    assert!(options
        .iter()
        .filter_map(Json::as_str)
        .any(|text| text.starts_with("--group-by")));
    assert!(options
        .iter()
        .filter_map(Json::as_str)
        .any(|text| text == "--opportunities"));
    for topic in ["impact", "evidence"] {
        let help = run(&["help", topic, "--json"]);
        assert_eq!(help.code, 0, "stderr: {}", help.stderr);
        let doc = parse_json(&help.stdout);
        assert_eq!(string_field(&doc, "command"), Some(topic));
    }
    let completion = run(&["completion", "bash"]);
    assert_eq!(completion.code, 0, "stderr: {}", completion.stderr);
    for needle in ["impact", "evidence", "--against", "--group-by"] {
        assert!(
            completion.stdout.contains(needle),
            "completion missing {needle}"
        );
    }
    let schema_ref = run(&["evidence", "--schema", "--json"]);
    assert_eq!(schema_ref.code, 0, "stderr: {}", schema_ref.stderr);
    let ref_doc = parse_json(&schema_ref.stdout);
    assert_eq!(
        string_field(&ref_doc, "output_schema"),
        Some("tekmerion.evidence-portable/1")
    );
    let impact_schema_ref = run(&["impact", "--schema", "--json"]);
    assert_eq!(impact_schema_ref.code, 0);
    assert_eq!(
        string_field(&parse_json(&impact_schema_ref.stdout), "output_schema"),
        Some("tekmerion.evidence-impact/1")
    );
}
