//! T11.131.6b integration tests: native Rust ports of the sealed selector,
//! classification, manifest/freeze and reserve-scope tooling.
//!
//! Fixtures under `tests/fixtures/t11_131_6b/` were recorded from the Python
//! prototypes before the port; these tests invoke only native Rust binaries
//! and run without a Python runtime. No real sealed spend, mutation, network
//! or proof action is performed: all write modes run on temporary copies of
//! compact fixtures.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicU64, Ordering};

use tekmerion::tools::sha256;

static COUNTER: AtomicU64 = AtomicU64::new(0);

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn fixtures() -> PathBuf {
    repo_root().join("tests/fixtures/t11_131_6b")
}

fn temp_dir(tag: &str) -> PathBuf {
    let path = std::env::temp_dir().join(format!(
        "tekmerion-t11-131-6b-{tag}-{}-{}",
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
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                let mode = fs::metadata(&target).unwrap().permissions().mode();
                if mode & 0o111 != 0 {
                    let mut permissions = fs::metadata(&target).unwrap().permissions();
                    permissions.set_mode(mode | 0o755);
                    fs::set_permissions(&target, permissions).unwrap();
                }
            }
        }
    }
}

fn fixture_copy(name: &str) -> PathBuf {
    let tmp = temp_dir(name);
    copy_dir(&fixtures().join(name).join("root"), &tmp);
    tmp
}

fn run_bin_in(bin: &str, args: &[&str], root: &Path, cwd: &Path) -> Output {
    let mut command = Command::new(bin);
    command
        .args(args)
        .current_dir(cwd)
        .env("TEKMERION_REPO_ROOT", root);
    command
        .output()
        .unwrap_or_else(|error| panic!("running {bin}: {error}"))
}

fn run_bin_root(bin: &str, args: &[&str], root: &Path) -> Output {
    run_bin_in(bin, args, root, root)
}

fn stdout(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

fn fixture_text(rel: &str) -> String {
    let path = fixtures().join(rel);
    fs::read_to_string(&path).unwrap_or_else(|e| panic!("fixture {}: {e}", path.display()))
}

fn assert_file_eq(actual: &Path, expected: &Path) {
    let got = fs::read(actual).unwrap_or_else(|e| panic!("read {}: {e}", actual.display()));
    let want = fs::read(expected).unwrap_or_else(|e| panic!("read {}: {e}", expected.display()));
    assert_eq!(
        sha256::hex(&got),
        sha256::hex(&want),
        "file bytes differ: {} vs {}",
        actual.display(),
        expected.display()
    );
    assert_eq!(got, want, "{} != {}", actual.display(), expected.display());
}

// ---------------------------------------------------------------------------
// extract_sealed_queries
// ---------------------------------------------------------------------------

#[test]
fn extract_sealed_queries_default_and_problems_parity() {
    for (mode, extra) in [
        ("default", Vec::<&str>::new()),
        ("problems", vec!["--query-from-problems"]),
    ] {
        let root = fixture_copy("extract_sealed_queries");
        let mut args = vec![
            "--out",
            "research/sealed/queries.json",
            "--queries-dir",
            "research/sealed/queries",
        ];
        args.extend(extra);
        let output = run_bin_root(env!("CARGO_BIN_EXE_extract_sealed_queries"), &args, &root);
        assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
        assert_eq!(
            stdout(&output),
            fixture_text(&format!(
                "extract_sealed_queries/expected_{mode}_stdout.txt"
            ))
        );
        assert_eq!(
            stderr(&output),
            fixture_text(&format!(
                "extract_sealed_queries/expected_{mode}_stderr.txt"
            ))
        );
        assert_file_eq(
            &root.join("research/sealed/queries.json"),
            &fixtures()
                .join("extract_sealed_queries")
                .join(format!("expected_{mode}_queries.json")),
        );
        for entry in
            fs::read_dir(fixtures().join(format!("extract_sealed_queries/expected_{mode}_queries")))
                .unwrap()
        {
            let entry = entry.unwrap();
            assert_file_eq(
                &root.join("research/sealed/queries").join(entry.file_name()),
                &entry.path(),
            );
        }
        // The s2n-bignum-bench tree must never be consulted.
        assert!(!fixture_text(&format!(
            "extract_sealed_queries/expected_{mode}_queries/arm.alpha.ALPHA_CORRECT.txt"
        ))
        .contains("WRONG"));
        let _ = fs::remove_dir_all(&root);
    }
    let root = fixture_copy("extract_sealed_queries");
    let bad = run_bin_root(
        env!("CARGO_BIN_EXE_extract_sealed_queries"),
        &["--bogus"],
        &root,
    );
    assert_eq!(bad.status.code(), Some(2));
    let _ = fs::remove_dir_all(&root);
}

// ---------------------------------------------------------------------------
// make_sealed_manifest
// ---------------------------------------------------------------------------

#[test]
fn make_sealed_manifest_parity_and_refusal() {
    let root = fixture_copy("make_sealed_manifest");
    let output = run_bin_root(env!("CARGO_BIN_EXE_make_sealed_manifest"), &[], &root);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    assert_eq!(
        stdout(&output),
        fixture_text("make_sealed_manifest/expected_stdout.txt")
    );
    assert_eq!(
        stderr(&output),
        fixture_text("make_sealed_manifest/expected_stderr.txt")
    );
    assert_file_eq(
        &root.join("research/sealed/harness-manifest.json"),
        &fixtures().join("make_sealed_manifest/expected_harness-manifest.json"),
    );
    let _ = fs::remove_dir_all(&root);

    let bad_root = fixture_copy("make_sealed_manifest");
    fs::write(bad_root.join(".bench/obj/alpha.o"), b"tampered\n").unwrap();
    let bad = run_bin_root(env!("CARGO_BIN_EXE_make_sealed_manifest"), &[], &bad_root);
    assert_eq!(bad.status.code(), Some(2));
    assert_eq!(
        stdout(&bad),
        fixture_text("make_sealed_manifest/refusal_stdout.txt")
    );
    assert!(
        stderr(&bad).contains("REFUSE: target 'arm.alpha.ALPHA_CORRECT' object digest mismatch")
    );
    assert!(!bad_root
        .join("research/sealed/harness-manifest.json")
        .exists());
    let _ = fs::remove_dir_all(&bad_root);
}

// ---------------------------------------------------------------------------
// freeze_sealed_engine
// ---------------------------------------------------------------------------

#[test]
fn freeze_sealed_engine_parity_and_missing_engine_refusal() {
    let root = fixture_copy("freeze_sealed_engine");
    let path_env = format!("{}:/usr/bin:/bin", root.join("bin").to_string_lossy());
    let output = Command::new(env!("CARGO_BIN_EXE_freeze_sealed_engine"))
        .args(["--out", "research/sealed/frozen.json"])
        .current_dir(&root)
        .env("TEKMERION_REPO_ROOT", &root)
        .env("PATH", path_env)
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    assert_eq!(
        stdout(&output),
        fixture_text("freeze_sealed_engine/expected_stdout.txt")
    );
    assert_file_eq(
        &root.join("research/sealed/frozen.json"),
        &fixtures().join("freeze_sealed_engine/expected_frozen.json"),
    );
    let _ = fs::remove_dir_all(&root);

    let bad_root = fixture_copy("freeze_sealed_engine");
    fs::remove_file(bad_root.join("target/release/emit")).unwrap();
    let bad = Command::new(env!("CARGO_BIN_EXE_freeze_sealed_engine"))
        .args(["--out", "research/sealed/frozen.json"])
        .current_dir(&bad_root)
        .env("TEKMERION_REPO_ROOT", &bad_root)
        .env("PATH", ":/usr/bin:/bin")
        .output()
        .unwrap();
    assert_eq!(bad.status.code(), Some(1));
    assert!(stderr(&bad).contains("no engine binary 'emit'"));
    let _ = fs::remove_dir_all(&bad_root);
}

// ---------------------------------------------------------------------------
// classify_reserve (xcii678)
// ---------------------------------------------------------------------------

#[test]
fn classify_reserve_parity_and_proof_guard() {
    let root = fixture_copy("classify_reserve");
    let output = run_bin_root(
        env!("CARGO_BIN_EXE_xcii678_classify_reserve"),
        &[
            "--reserve",
            "research/axis-a/sealed-reserve.json",
            "--write",
            "--out",
            "research/experiments/xcii678/reserve-classification.json",
        ],
        &root,
    );
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    assert_eq!(
        stdout(&output),
        fixture_text("classify_reserve/expected_stdout.txt")
    );
    assert_eq!(
        stderr(&output),
        fixture_text("classify_reserve/expected_stderr.txt")
    );
    assert_file_eq(
        &root.join("research/experiments/xcii678/reserve-classification.json"),
        &fixtures().join("classify_reserve/expected_reserve-classification.json"),
    );
    let _ = fs::remove_dir_all(&root);

    let bad_root = fixture_copy("classify_reserve");
    let proof = bad_root.join(".bench/s2n-bignum/x86/proofs/bignum_deamont_p384.ml");
    fs::create_dir_all(proof.parent().unwrap()).unwrap();
    fs::write(&proof, "proof text must not be read\n").unwrap();
    let bad = run_bin_root(
        env!("CARGO_BIN_EXE_xcii678_classify_reserve"),
        &[
            "--reserve",
            ".bench/s2n-bignum/x86/proofs/bignum_deamont_p384.ml",
            "--write",
            "--out",
            "out.json",
        ],
        &bad_root,
    );
    assert_eq!(bad.status.code(), Some(1));
    assert!(stderr(&bad).contains("forbidden path open"));
    assert!(!bad_root.join("out.json").exists());
    let _ = fs::remove_dir_all(&bad_root);
}

// ---------------------------------------------------------------------------
// reserve_scope
// ---------------------------------------------------------------------------

#[test]
fn reserve_scope_v1_v4_parity_and_refusals() {
    let root = fixture_copy("reserve_scope");
    let cases: [(&str, Vec<&str>); 7] = [
        (
            "class_v1",
            vec!["--class", "fixed_width_x86_demont_inverse_mod"],
        ),
        ("class_missing", vec!["--class", "nonexistent"]),
        ("rows_v1", vec!["--rows", "rows.json"]),
        ("summary_v1", vec![]),
        (
            "class_v4",
            vec![
                "--witnesses",
                "witnesses_v4.json",
                "--schema-version",
                "v4",
                "--contracts",
                "research/axis-a/reserve-target-contracts-v4.json",
                "--class",
                "fixed_width_x86_demont_inverse_mod",
            ],
        ),
        (
            "rows_v4",
            vec![
                "--witnesses",
                "witnesses_v4.json",
                "--schema-version",
                "v4",
                "--contracts",
                "research/axis-a/reserve-target-contracts-v4.json",
                "--rows",
                "rows.json",
            ],
        ),
        (
            "summary_v4",
            vec![
                "--witnesses",
                "witnesses_v4.json",
                "--schema-version",
                "v4",
                "--contracts",
                "research/axis-a/reserve-target-contracts-v4.json",
            ],
        ),
    ];
    for (name, args) in cases {
        let output = run_bin_root(env!("CARGO_BIN_EXE_reserve_scope"), &args, &root);
        let expected_rc: i32 = fixture_text(&format!("reserve_scope/{name}_rc.txt"))
            .trim()
            .parse()
            .unwrap();
        assert_eq!(
            output.status.code(),
            Some(expected_rc),
            "{name}: stderr={}",
            stderr(&output)
        );
        assert_eq!(
            stdout(&output),
            fixture_text(&format!("reserve_scope/{name}_stdout.txt")),
            "{name} stdout mismatch"
        );
        assert_eq!(
            stderr(&output),
            fixture_text(&format!("reserve_scope/{name}_stderr.txt")),
            "{name} stderr mismatch"
        );
    }
    let bad = run_bin_root(
        env!("CARGO_BIN_EXE_reserve_scope"),
        &["--schema-version", "v9"],
        &root,
    );
    assert_eq!(bad.status.code(), Some(2));
    let _ = fs::remove_dir_all(&root);
}

// ---------------------------------------------------------------------------
// select_sealed_targets
// ---------------------------------------------------------------------------

#[test]
fn select_sealed_targets_parity_and_recheck() {
    let root = fixture_copy("select_sealed_targets");
    let gen = run_bin_root(
        env!("CARGO_BIN_EXE_select_sealed_targets"),
        &[
            "--per-arch",
            "2",
            "--min-distinct-ops",
            "2",
            "--out",
            "research/sealed/targets.json",
        ],
        &root,
    );
    assert_eq!(gen.status.code(), Some(0), "{}", stderr(&gen));
    assert_eq!(
        stdout(&gen),
        fixture_text("select_sealed_targets/gen_stdout.txt")
    );
    assert_eq!(
        stderr(&gen),
        fixture_text("select_sealed_targets/gen_stderr.txt")
    );
    assert_file_eq(
        &root.join("research/sealed/targets.json"),
        &fixtures().join("select_sealed_targets/expected_targets.json"),
    );
    let live = run_bin_root(
        env!("CARGO_BIN_EXE_select_sealed_targets"),
        &[
            "--per-arch",
            "2",
            "--min-distinct-ops",
            "2",
            "--live-touched",
            "--out",
            "research/sealed/targets-live.json",
        ],
        &root,
    );
    assert_eq!(live.status.code(), Some(0), "{}", stderr(&live));
    assert_eq!(
        stdout(&live),
        fixture_text("select_sealed_targets/live_stdout.txt")
    );
    assert_file_eq(
        &root.join("research/sealed/targets-live.json"),
        &fixtures().join("select_sealed_targets/expected_targets_live.json"),
    );
    let excluded = run_bin_root(
        env!("CARGO_BIN_EXE_select_sealed_targets"),
        &[
            "--per-arch",
            "2",
            "--min-distinct-ops",
            "2",
            "--exclude-task",
            "arm.mul.ARM_MUL_CORRECT",
            "--allow-partial",
            "--out",
            "research/sealed/targets-excluded.json",
        ],
        &root,
    );
    assert_eq!(excluded.status.code(), Some(0), "{}", stderr(&excluded));
    assert_eq!(
        stdout(&excluded),
        fixture_text("select_sealed_targets/exclude_stdout.txt")
    );
    assert_file_eq(
        &root.join("research/sealed/targets-excluded.json"),
        &fixtures().join("select_sealed_targets/expected_targets_excluded.json"),
    );
    let recheck = run_bin_root(
        env!("CARGO_BIN_EXE_select_sealed_targets"),
        &[
            "--recheck",
            "--manifest",
            "research/sealed/targets.json",
            "--receipts",
            "research/receipts",
        ],
        &root,
    );
    assert_eq!(recheck.status.code(), Some(0), "{}", stderr(&recheck));
    assert_eq!(
        stdout(&recheck),
        fixture_text("select_sealed_targets/recheck_stdout.txt")
    );
    assert_eq!(
        stderr(&recheck),
        fixture_text("select_sealed_targets/recheck_stderr.txt")
    );
    let failure = run_bin_root(
        env!("CARGO_BIN_EXE_select_sealed_targets"),
        &[
            "--per-arch",
            "99",
            "--min-distinct-ops",
            "2",
            "--out",
            "research/sealed/none.json",
        ],
        &root,
    );
    assert_eq!(failure.status.code(), Some(2));
    assert_eq!(
        stdout(&failure),
        fixture_text("select_sealed_targets/failure_stdout.txt")
    );
    assert_eq!(
        stderr(&failure),
        fixture_text("select_sealed_targets/failure_stderr.txt")
    );
    assert!(!root.join("research/sealed/none.json").exists());
    let _ = fs::remove_dir_all(&root);
}

// ---------------------------------------------------------------------------
// self_containment_status
// ---------------------------------------------------------------------------

#[test]
fn self_containment_status_summary_write_check_and_refusal() {
    let root = fixture_copy("self_containment_status");
    let summary = run_bin_root(env!("CARGO_BIN_EXE_self_containment_status"), &[], &root);
    assert_eq!(summary.status.code(), Some(0), "{}", stderr(&summary));
    assert_eq!(
        stdout(&summary),
        fixture_text("self_containment_status/summary_stdout.txt")
    );
    assert_eq!(
        stderr(&summary),
        fixture_text("self_containment_status/summary_stderr.txt")
    );
    let write = run_bin_root(
        env!("CARGO_BIN_EXE_self_containment_status"),
        &["--write"],
        &root,
    );
    assert_eq!(write.status.code(), Some(0), "{}", stderr(&write));
    assert_eq!(
        stdout(&write),
        fixture_text("self_containment_status/write_stdout.txt")
    );
    assert_file_eq(
        &root.join("research/axis-a/self-containment-admission-status.json"),
        &fixtures().join("self_containment_status/expected_status.json"),
    );
    assert_file_eq(
        &root.join("research/axis-a/self-containment-admission-status.md"),
        &fixtures().join("self_containment_status/expected_status.md"),
    );
    let check = run_bin_root(
        env!("CARGO_BIN_EXE_self_containment_status"),
        &["--check"],
        &root,
    );
    assert_eq!(check.status.code(), Some(0), "{}", stderr(&check));
    assert_eq!(
        stdout(&check),
        fixture_text("self_containment_status/check_stdout.txt")
    );
    // Drift is refused.
    fs::write(
        root.join("research/axis-a/self-containment-admission-status.md"),
        "drift\n",
    )
    .unwrap();
    let drift = run_bin_root(
        env!("CARGO_BIN_EXE_self_containment_status"),
        &["--check"],
        &root,
    );
    assert_eq!(drift.status.code(), Some(1));
    assert!(stderr(&drift).contains("DRIFT"));
    let _ = fs::remove_dir_all(&root);

    let bad_root = fixture_copy("self_containment_status");
    fs::remove_file(bad_root.join("tools/answer_self_containment_allowlist.json")).unwrap();
    let bad = run_bin_root(
        env!("CARGO_BIN_EXE_self_containment_status"),
        &[],
        &bad_root,
    );
    assert_eq!(bad.status.code(), Some(2));
    assert!(stderr(&bad).contains("self_containment_status: REFUSED: scanner allowlist missing"));
    let _ = fs::remove_dir_all(&bad_root);
}

// ---------------------------------------------------------------------------
// sealed_refusal_census
// ---------------------------------------------------------------------------

#[test]
fn sealed_refusal_census_stage_classification_parity_and_refusal() {
    let root = fixture_copy("sealed_refusal_census");
    let output = run_bin_root(
        env!("CARGO_BIN_EXE_sealed_refusal_census"),
        &[
            "--manifest",
            "manifest.json",
            "--out-json",
            "out/sealed-refusals.json",
            "--out-md",
            "out/sealed-refusals.md",
            "--compiler",
            "tools/fake_compiler.sh",
        ],
        &root,
    );
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    assert_eq!(
        stdout(&output),
        fixture_text("sealed_refusal_census/expected_stdout.txt")
    );
    assert_eq!(
        stderr(&output),
        fixture_text("sealed_refusal_census/expected_stderr.txt")
    );
    assert_file_eq(
        &root.join("out/sealed-refusals.json"),
        &fixtures().join("sealed_refusal_census/expected_refusals.json"),
    );
    assert_file_eq(
        &root.join("out/sealed-refusals.md"),
        &fixtures().join("sealed_refusal_census/expected_refusals.md"),
    );
    let _ = fs::remove_dir_all(&root);

    let bad_root = fixture_copy("sealed_refusal_census");
    let manifest_path = bad_root.join("manifest.json");
    let mut manifest = fs::read_to_string(&manifest_path).unwrap();
    // Corrupt the first recorded object digest.
    if let Some(pos) = manifest.find("\"object_sha256\": \"") {
        let start = pos + "\"object_sha256\": \"".len();
        let mut bytes = manifest.into_bytes();
        bytes[start] = if bytes[start] == b'0' { b'1' } else { b'0' };
        manifest = String::from_utf8(bytes).unwrap();
    }
    fs::write(&manifest_path, manifest).unwrap();
    let bad = run_bin_root(
        env!("CARGO_BIN_EXE_sealed_refusal_census"),
        &[
            "--manifest",
            "manifest.json",
            "--out-json",
            "out2/refusals.json",
            "--out-md",
            "out2/refusals.md",
            "--compiler",
            "tools/fake_compiler.sh",
        ],
        &bad_root,
    );
    assert_eq!(bad.status.code(), Some(2));
    assert!(
        stderr(&bad).contains("digest-mismatch task=arm.close.CLOSE object_path"),
        "{}",
        stderr(&bad)
    );
    assert!(!bad_root.join("out2/refusals.json").exists());
    let _ = fs::remove_dir_all(&bad_root);

    let missing_root = fixture_copy("sealed_refusal_census");
    let missing_manifest = run_bin_root(
        env!("CARGO_BIN_EXE_sealed_refusal_census"),
        &["--manifest", "missing.json"],
        &missing_root,
    );
    assert_eq!(missing_manifest.status.code(), Some(2));
    assert!(stderr(&missing_manifest).contains("manifest not found"));
    let _ = fs::remove_dir_all(&missing_root);
}

// ---------------------------------------------------------------------------
// frozen_artifact
// ---------------------------------------------------------------------------

#[test]
fn frozen_artifact_verify_list_restore_and_store_parity() {
    let root = fixture_copy("frozen_artifact");
    let cases: [(&str, Vec<&str>); 5] = [
        (
            "verify",
            vec![
                "verify",
                "--manifest",
                "research/sealed/frozen.json",
                "--store",
                "research/sealed/artifacts",
            ],
        ),
        (
            "list",
            vec![
                "list",
                "--manifest",
                "research/sealed/frozen.json",
                "--store",
                "research/sealed/artifacts",
            ],
        ),
        (
            "restore",
            vec![
                "restore",
                "--manifest",
                "research/sealed/frozen.json",
                "--store",
                "research/sealed/artifacts",
                "--name",
                "emit_x86",
                "--to",
                "restored/emit_x86.bin",
            ],
        ),
        (
            "restore_digest",
            vec![
                "restore",
                "--manifest",
                "research/sealed/frozen.json",
                "--store",
                "research/sealed/artifacts",
                "--digest",
                "c0d7e27058a5225343468a8e0049b17b9f2c2850447c6e65dc8c0c9ebf4e0048",
                "--to",
                "restored/emit.bin",
                "--no-executable",
            ],
        ),
        (
            "restore_missing_name",
            vec![
                "restore",
                "--manifest",
                "research/sealed/frozen.json",
                "--store",
                "research/sealed/artifacts",
                "--name",
                "nope",
                "--to",
                "restored/none.bin",
            ],
        ),
    ];
    for (name, args) in cases {
        let output = run_bin_root(env!("CARGO_BIN_EXE_frozen_artifact"), &args, &root);
        let expected_rc: i32 = fixture_text(&format!("frozen_artifact/{name}_rc.txt"))
            .trim()
            .parse()
            .unwrap();
        assert_eq!(
            output.status.code(),
            Some(expected_rc),
            "{name}: {}",
            stderr(&output)
        );
        assert_eq!(
            stdout(&output),
            fixture_text(&format!("frozen_artifact/{name}_stdout.txt")),
            "{name} stdout"
        );
        assert_eq!(
            stderr(&output),
            fixture_text(&format!("frozen_artifact/{name}_stderr.txt")),
            "{name} stderr"
        );
    }
    assert_file_eq(
        &root.join("restored/emit_x86.bin"),
        &fixtures().join("frozen_artifact/expected_restored_emit_x86.bin"),
    );
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = fs::metadata(root.join("restored/emit_x86.bin"))
            .unwrap()
            .permissions()
            .mode();
        assert!(mode & 0o111 != 0, "restored executable mode was {mode:o}");
        let mode2 = fs::metadata(root.join("restored/emit.bin"))
            .unwrap()
            .permissions()
            .mode();
        assert_eq!(mode2 & 0o111, 0);
    }
    let _ = fs::remove_dir_all(&root);

    let missing_root = fixture_copy("frozen_artifact");
    fs::remove_file(
        missing_root
            .join("research/sealed/artifacts/sha256/c0d7e27058a5225343468a8e0049b17b9f2c2850447c6e65dc8c0c9ebf4e0048.xz"),
    )
    .unwrap();
    let missing = run_bin_root(
        env!("CARGO_BIN_EXE_frozen_artifact"),
        &[
            "verify",
            "--manifest",
            "research/sealed/frozen.json",
            "--store",
            "research/sealed/artifacts",
        ],
        &missing_root,
    );
    assert_eq!(missing.status.code(), Some(1));
    assert_eq!(
        stdout(&missing),
        fixture_text("frozen_artifact/verify_missing_stdout.txt")
    );
    assert_eq!(
        stderr(&missing),
        fixture_text("frozen_artifact/verify_missing_stderr.txt")
    );
    let _ = fs::remove_dir_all(&missing_root);

    // store mode uses the system xz encoder; compare structure and round-trip
    // rather than exact compressed byte counts (Python liblzma vs xz header).
    let store_root = fixture_copy("frozen_artifact");
    let _ = fs::remove_dir_all(store_root.join("research/sealed/artifacts"));
    let store = run_bin_root(
        env!("CARGO_BIN_EXE_frozen_artifact"),
        &[
            "store",
            "--manifest",
            "research/sealed/frozen.json",
            "--store",
            "research/sealed/artifacts",
        ],
        &store_root,
    );
    assert_eq!(store.status.code(), Some(0), "{}", stderr(&store));
    let out = stdout(&store);
    assert!(out.contains("store: emit digest=c0d7e27058a5225343468a8e0049b17b9f2c2850447c6e65dc8c0c9ebf4e0048 uncompressed=200 stored="), "{out}");
    assert!(out.contains("store: emit_x86 digest=48421e78b5142c72bcde959e5f4270f2a47c606950ea1a8c5aebe94145c68076 uncompressed=288 stored="), "{out}");
    assert!(
        out.contains("store=ok stored=2 total_store_bytes="),
        "{out}"
    );
    let verify = run_bin_root(
        env!("CARGO_BIN_EXE_frozen_artifact"),
        &[
            "verify",
            "--manifest",
            "research/sealed/frozen.json",
            "--store",
            "research/sealed/artifacts",
        ],
        &store_root,
    );
    assert_eq!(verify.status.code(), Some(0), "{}", stderr(&verify));
    assert!(stdout(&verify).starts_with("verify: emit ok digest="));
    let restore = run_bin_root(
        env!("CARGO_BIN_EXE_frozen_artifact"),
        &[
            "restore",
            "--manifest",
            "research/sealed/frozen.json",
            "--store",
            "research/sealed/artifacts",
            "--name",
            "emit_x86",
            "--to",
            "restored/emit_x86.bin",
        ],
        &store_root,
    );
    assert_eq!(restore.status.code(), Some(0), "{}", stderr(&restore));
    assert_file_eq(
        &store_root.join("restored/emit_x86.bin"),
        &fixtures().join("frozen_artifact/expected_restored_emit_x86.bin"),
    );
    let _ = fs::remove_dir_all(&store_root);

    let self_root = fixture_copy("frozen_artifact");
    let self_test = run_bin_root(
        env!("CARGO_BIN_EXE_frozen_artifact"),
        &["--self-test"],
        &self_root,
    );
    assert_eq!(self_test.status.code(), Some(0), "{}", stderr(&self_test));
    let self_out = stdout(&self_test);
    for label in [
        "frozen_artifact self-test ok valid store verifies",
        "frozen_artifact self-test ok missing artifact fails",
        "frozen_artifact self-test ok mismatched artifact fails",
        "frozen_artifact self-test ok restore reproduces the digest",
        "frozen_artifact self-test ok (0 failure(s))",
    ] {
        assert!(self_out.contains(label), "missing {label:?} in {self_out}");
    }
    let _ = fs::remove_dir_all(&self_root);
}

// ---------------------------------------------------------------------------
// sealed_spend_gate (plan-only routing gate + attempt budget)
// ---------------------------------------------------------------------------

#[test]
fn sealed_spend_gate_plan_gate_and_attempt_budget_parity() {
    let root = fixture_copy("sealed_spend_gate");
    let cases: [(&str, Vec<&str>); 6] = [
        (
            "explicit_ok",
            vec![
                "--task",
                "arm.demo.DEMO_CORRECT",
                "--arch",
                "arm",
                "--op",
                "tomont",
                "--object",
                ".bench/obj/tomont.o",
                "--query",
                ".bench/q/tomont.txt",
                "--frozen",
                "research/sealed/frozen.json",
            ],
        ),
        (
            "prereg_ok",
            vec!["--preregistration", "research/sealed/prereg.json"],
        ),
        (
            "prereg_budget_ok",
            vec![
                "--preregistration",
                "research/sealed/prereg-budget.json",
                "--require-attempt-budget",
            ],
        ),
        (
            "prereg_missing_budget",
            vec![
                "--preregistration",
                "research/sealed/prereg-missing-budget.json",
                "--require-attempt-budget",
            ],
        ),
        (
            "prereg_unlimited",
            vec![
                "--preregistration",
                "research/sealed/prereg-unlimited.json",
                "--require-attempt-budget",
            ],
        ),
        (
            "route_mismatch",
            vec![
                "--task",
                "arm.demo.DEMO_CORRECT",
                "--arch",
                "arm",
                "--op",
                "cmul",
                "--object",
                ".bench/obj/tomont.o",
                "--query",
                ".bench/q/tomont.txt",
                "--frozen",
                "research/sealed/frozen.json",
            ],
        ),
    ];
    for (name, args) in cases {
        let output = run_bin_root(env!("CARGO_BIN_EXE_sealed_spend_gate"), &args, &root);
        let expected_rc: i32 = fixture_text(&format!("sealed_spend_gate/{name}_rc.txt"))
            .trim()
            .parse()
            .unwrap();
        assert_eq!(
            output.status.code(),
            Some(expected_rc),
            "{name}: {}",
            stderr(&output)
        );
        assert_eq!(
            stdout(&output),
            fixture_text(&format!("sealed_spend_gate/{name}_stdout.txt")),
            "{name} stdout"
        );
        assert_eq!(
            stderr(&output),
            fixture_text(&format!("sealed_spend_gate/{name}_stderr.txt")),
            "{name} stderr"
        );
    }
    let _ = fs::remove_dir_all(&root);

    let writes_root = fixture_copy("sealed_spend_gate");
    fs::copy(
        writes_root.join("tools/sealed_jail_writes.sh"),
        writes_root.join("tools/sealed_jail.sh"),
    )
    .unwrap();
    let writes = run_bin_root(
        env!("CARGO_BIN_EXE_sealed_spend_gate"),
        &["--preregistration", "research/sealed/prereg.json"],
        &writes_root,
    );
    assert_eq!(writes.status.code(), Some(1));
    assert_eq!(
        stdout(&writes),
        fixture_text("sealed_spend_gate/writes_answer_stdout.txt")
    );
    assert_eq!(
        stderr(&writes),
        fixture_text("sealed_spend_gate/writes_answer_stderr.txt")
    );
    let _ = fs::remove_dir_all(&writes_root);

    let usage_root = fixture_copy("sealed_spend_gate");
    let usage = run_bin_root(env!("CARGO_BIN_EXE_sealed_spend_gate"), &[], &usage_root);
    assert_eq!(usage.status.code(), Some(2));
    let mutual = run_bin_root(
        env!("CARGO_BIN_EXE_sealed_spend_gate"),
        &[
            "--preregistration",
            "research/sealed/prereg.json",
            "--task",
            "x",
        ],
        &usage_root,
    );
    assert_eq!(mutual.status.code(), Some(2));
    let budget_requires_prereg = run_bin_root(
        env!("CARGO_BIN_EXE_sealed_spend_gate"),
        &[
            "--task",
            "t",
            "--arch",
            "arm",
            "--op",
            "tomont",
            "--object",
            ".bench/obj/tomont.o",
            "--query",
            ".bench/q/tomont.txt",
            "--require-attempt-budget",
        ],
        &usage_root,
    );
    assert_eq!(budget_requires_prereg.status.code(), Some(2));
    let _ = fs::remove_dir_all(&usage_root);
}

// ---------------------------------------------------------------------------
// select_population3
// ---------------------------------------------------------------------------

#[test]
fn select_population3_parity_dry_run_and_manifest() {
    let root = fixture_copy("select_population3");
    let dry = run_bin_root(
        env!("CARGO_BIN_EXE_sealed_population3_select_population3"),
        &["--dry-run"],
        &root,
    );
    assert_eq!(dry.status.code(), Some(0), "{}", stderr(&dry));
    assert_eq!(
        stdout(&dry),
        fixture_text("select_population3/dry_run_stdout.txt")
    );
    assert_eq!(
        stderr(&dry),
        fixture_text("select_population3/dry_run_stderr.txt")
    );
    assert!(!root
        .join("research/sealed/population3/targets.json")
        .exists());

    let write = run_bin_root(
        env!("CARGO_BIN_EXE_sealed_population3_select_population3"),
        &["--out", "research/sealed/population3/targets.json"],
        &root,
    );
    assert_eq!(write.status.code(), Some(0), "{}", stderr(&write));
    assert_eq!(
        stdout(&write),
        fixture_text("select_population3/write_stdout.txt")
    );
    assert_eq!(
        stderr(&write),
        fixture_text("select_population3/write_stderr.txt")
    );
    assert_file_eq(
        &root.join("research/sealed/population3/targets.json"),
        &fixtures().join("select_population3/expected_targets.json"),
    );
    let _ = fs::remove_dir_all(&root);
}

// ---------------------------------------------------------------------------
// select_reserve3
// ---------------------------------------------------------------------------

fn reserve3_fixture_copy() -> PathBuf {
    let root = fixture_copy("select_reserve3");
    fs::create_dir_all(root.join("tools")).unwrap();
    fs::copy(
        root.join("tools/reserve_scope.py.dat"),
        root.join("tools/reserve_scope.py"),
    )
    .unwrap();
    root
}

#[test]
fn select_reserve3_witness_gate_parity_and_empty_refusal() {
    let root = reserve3_fixture_copy();
    let selection = run_bin_root(
        env!("CARGO_BIN_EXE_sealed_reserve3_select_reserve3"),
        &[],
        &root,
    );
    assert_eq!(selection.status.code(), Some(0), "{}", stderr(&selection));
    assert_eq!(
        stdout(&selection),
        fixture_text("select_reserve3/selection_stdout.txt")
    );
    assert_eq!(
        stderr(&selection),
        fixture_text("select_reserve3/selection_stderr.txt")
    );

    let write = run_bin_root(
        env!("CARGO_BIN_EXE_sealed_reserve3_select_reserve3"),
        &[
            "--write-targets",
            "--out",
            "research/sealed/reserve3/targets.json",
        ],
        &root,
    );
    assert_eq!(write.status.code(), Some(0), "{}", stderr(&write));
    assert_eq!(
        stdout(&write),
        fixture_text("select_reserve3/write_targets_stdout.txt")
    );
    assert_file_eq(
        &root.join("research/sealed/reserve3/targets.json"),
        &fixtures().join("select_reserve3/expected_targets.json"),
    );

    let hashed = run_bin_root(
        env!("CARGO_BIN_EXE_sealed_reserve3_select_reserve3"),
        &[
            "--write-targets",
            "--hash-specs",
            "--out",
            "research/sealed/reserve3/targets-hashed.json",
        ],
        &root,
    );
    assert_eq!(hashed.status.code(), Some(0), "{}", stderr(&hashed));
    assert_eq!(
        stdout(&hashed),
        fixture_text("select_reserve3/write_targets_hashed_stdout.txt")
    );
    assert_file_eq(
        &root.join("research/sealed/reserve3/targets-hashed.json"),
        &fixtures().join("select_reserve3/expected_targets_hashed.json"),
    );
    let _ = fs::remove_dir_all(&root);

    let empty_root = reserve3_fixture_copy();
    fs::write(
        empty_root.join("research/axis-a/reserve-shape-witnesses.json"),
        "{\n  \"schema\": \"tekmerion.reserve-shape-witnesses/v1\",\n  \"classes\": {}\n}\n",
    )
    .unwrap();
    let empty = run_bin_root(
        env!("CARGO_BIN_EXE_sealed_reserve3_select_reserve3"),
        &[],
        &empty_root,
    );
    assert_eq!(empty.status.code(), Some(0), "{}", stderr(&empty));
    assert_eq!(
        stdout(&empty),
        fixture_text("select_reserve3/empty_stdout.txt")
    );
    let empty_write = run_bin_root(
        env!("CARGO_BIN_EXE_sealed_reserve3_select_reserve3"),
        &[
            "--write-targets",
            "--out",
            "research/sealed/reserve3/no.json",
        ],
        &empty_root,
    );
    assert_eq!(empty_write.status.code(), Some(3));
    assert_eq!(
        stdout(&empty_write),
        fixture_text("select_reserve3/empty_write_stdout.txt")
    );
    assert!(!empty_root.join("research/sealed/reserve3/no.json").exists());
    let _ = fs::remove_dir_all(&empty_root);
}

// ---------------------------------------------------------------------------
// classify_sealed_targets
// ---------------------------------------------------------------------------

#[test]
fn classify_sealed_targets_parity_and_refusals() {
    let root = fixture_copy("classify_sealed_targets");
    let output = run_bin_root(
        env!("CARGO_BIN_EXE_classify_sealed_targets"),
        &[
            "--out",
            "research/sealed/strata.json",
            "--disassembler",
            "./fake_disasm.sh",
        ],
        &root,
    );
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    assert_eq!(
        stdout(&output),
        fixture_text("classify_sealed_targets/expected_stdout.txt")
    );
    assert_eq!(
        stderr(&output),
        fixture_text("classify_sealed_targets/expected_stderr.txt")
    );
    assert_file_eq(
        &root.join("research/sealed/strata.json"),
        &fixtures().join("classify_sealed_targets/expected_strata.json"),
    );
    let missing_tool = run_bin_root(
        env!("CARGO_BIN_EXE_classify_sealed_targets"),
        &[
            "--out",
            "research/sealed/strata2.json",
            "--disassembler",
            "./does-not-exist.sh",
        ],
        &root,
    );
    assert_eq!(missing_tool.status.code(), Some(2));
    assert!(stderr(&missing_tool).contains("not found"));
    let _ = fs::remove_dir_all(&root);

    let bad_root = fixture_copy("classify_sealed_targets");
    let manifest_path = bad_root.join("research/sealed/targets.json");
    let mut raw = fs::read_to_string(&manifest_path).unwrap();
    raw.push(' ');
    fs::write(&manifest_path, raw).unwrap();
    let bad = run_bin_root(
        env!("CARGO_BIN_EXE_classify_sealed_targets"),
        &[
            "--out",
            "research/sealed/strata.json",
            "--disassembler",
            "./fake_disasm.sh",
        ],
        &bad_root,
    );
    assert_eq!(bad.status.code(), Some(2));
    assert!(stderr(&bad).contains("does not start with frozen prefix"));
    assert!(!bad_root.join("research/sealed/strata.json").exists());
    let _ = fs::remove_dir_all(&bad_root);
}
