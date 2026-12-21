//! T11.131.6f integration tests: native Rust ports of
//! `template_provenance.py`, `sealed_bench.py`, `profile_sealed_check.py` and
//! `self_containment_replay.py`.
//!
//! Fixtures under `tests/fixtures/t11_131_6f/` were recorded from the Python
//! prototypes before the port. These tests invoke only native Rust binaries and
//! library functions (plus host `git` for the deterministic template fixture
//! and the fixture shell script for sealed_bench); they run without a Python
//! runtime. Write-mode tests operate on temporary copies; no protected path,
//! sealed evidence or answer text is modified.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicU64, Ordering};

use tekmerion::tools::csv;
use tekmerion::tools::measurement_util::PValue;
use tekmerion::tools::self_containment_replay as scr;
use tekmerion::tools::sha256;
use tekmerion::tools::template_provenance as tp;

static COUNTER: AtomicU64 = AtomicU64::new(0);

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn fixtures() -> PathBuf {
    repo_root().join("tests/fixtures/t11_131_6f")
}

fn temp_dir(tag: &str) -> PathBuf {
    let path = std::env::temp_dir().join(format!(
        "tekmerion-t11-131-6f-{tag}-{}-{}",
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

fn fixture_text(rel: &str) -> String {
    let path = fixtures().join(rel);
    fs::read_to_string(&path).unwrap_or_else(|e| panic!("fixture {}: {e}", path.display()))
}

fn normalize_csv(text: &str) -> Vec<Vec<String>> {
    let mut rows = csv::parse(text).expect("valid CSV");
    if rows.len() > 1 {
        for row in rows.iter_mut().skip(1) {
            if row.len() > 9 {
                row[9] = "<DURATION>".to_string();
            }
        }
    }
    rows
}

// ---------------------------------------------------------------------------
// sealed_bench
// ---------------------------------------------------------------------------

#[test]
fn sealed_bench_parity_and_refusals() {
    let bin = env!("CARGO_BIN_EXE_sealed_bench");
    let base = fixtures().join("sealed_bench/root");
    let root = base.canonicalize().unwrap();
    let expected = base.join("expected");
    let dispatch = root.join("dispatch.sh");
    let tmp = temp_dir("sealed-bench");
    let out = tmp.join("results.csv");
    let wd = tmp.join("work");
    let compiler = format!("{} {{task}} {{out}}", dispatch.display());

    let args = vec![
        "--manifest".to_string(),
        root.join("manifest.json").to_string_lossy().into_owned(),
        "--compiler".to_string(),
        compiler.clone(),
        "--out".to_string(),
        out.to_string_lossy().into_owned(),
        "--workdir".to_string(),
        wd.to_string_lossy().into_owned(),
        "--timeout".to_string(),
        "10".to_string(),
        "--kernel-verdicts".to_string(),
        root.join("kernel_verdicts.json")
            .to_string_lossy()
            .into_owned(),
    ];
    let result = run_in(bin, &args, &repo_root(), &[]);
    assert_eq!(
        result.status.code(),
        Some(
            fs::read_to_string(expected.join("run.rc"))
                .unwrap()
                .trim()
                .parse()
                .unwrap()
        ),
        "{}",
        stderr(&result)
    );
    let got_stdout = stdout(&result).replace(&out.to_string_lossy().into_owned(), "<OUT>");
    assert_eq!(
        got_stdout,
        fs::read_to_string(expected.join("run.out")).unwrap()
    );
    assert_eq!(
        stderr(&result),
        fs::read_to_string(expected.join("run.err")).unwrap()
    );
    let got_rows = normalize_csv(&fs::read_to_string(&out).unwrap());
    let want_rows = normalize_csv(&fs::read_to_string(expected.join("results.csv.norm")).unwrap());
    assert_eq!(got_rows, want_rows, "normalized sealed-bench CSV parity");

    // Digest mismatch refusal: rc 2, exact normalized stderr.
    let bad_digest = run_in(
        bin,
        &[
            "--manifest".into(),
            root.join("bad_digest.json").to_string_lossy().into_owned(),
            "--compiler".into(),
            compiler.clone(),
            "--out".into(),
            tmp.join("bad.csv").to_string_lossy().into_owned(),
            "--workdir".into(),
            tmp.join("badwd").to_string_lossy().into_owned(),
        ],
        &repo_root(),
        &[],
    );
    assert_eq!(
        bad_digest.status.code(),
        Some(
            fs::read_to_string(expected.join("bad_digest.rc"))
                .unwrap()
                .trim()
                .parse()
                .unwrap()
        )
    );
    assert_eq!(
        stderr(&bad_digest).replace(&root.to_string_lossy().into_owned(), "<ROOT>"),
        fs::read_to_string(expected.join("bad_digest.err")).unwrap()
    );

    // Kernel-verdict validation refusal.
    let bad_verdicts = run_in(
        bin,
        &[
            "--manifest".into(),
            root.join("manifest.json").to_string_lossy().into_owned(),
            "--compiler".into(),
            compiler.clone(),
            "--out".into(),
            tmp.join("bv.csv").to_string_lossy().into_owned(),
            "--workdir".into(),
            tmp.join("bvwd").to_string_lossy().into_owned(),
            "--kernel-verdicts".into(),
            root.join("bad_verdicts.json")
                .to_string_lossy()
                .into_owned(),
        ],
        &repo_root(),
        &[],
    );
    assert_eq!(bad_verdicts.status.code(), Some(2));
    assert_eq!(
        stderr(&bad_verdicts).replace(&root.to_string_lossy().into_owned(), "<ROOT>"),
        fs::read_to_string(expected.join("bad_verdicts.err")).unwrap()
    );

    // Missing preflight stamp refusal.
    let preflight = run_in(
        bin,
        &[
            "--manifest".into(),
            root.join("manifest.json").to_string_lossy().into_owned(),
            "--compiler".into(),
            compiler.clone(),
            "--out".into(),
            tmp.join("pf.csv").to_string_lossy().into_owned(),
            "--workdir".into(),
            tmp.join("pfwd").to_string_lossy().into_owned(),
            "--require-preflight".into(),
        ],
        &repo_root(),
        &[],
    );
    assert_eq!(preflight.status.code(), Some(2));
    assert_eq!(
        stderr(&preflight).replace(&root.to_string_lossy().into_owned(), "<ROOT>"),
        fs::read_to_string(expected.join("preflight_missing.err")).unwrap()
    );

    // Preflight gate success and stale-digest refusal.
    let pf_out = tmp.join("pf_ok.csv");
    let preflight_ok = run_in(
        bin,
        &[
            "--manifest".into(),
            root.join("manifest.json").to_string_lossy().into_owned(),
            "--compiler".into(),
            compiler.clone(),
            "--out".into(),
            pf_out.to_string_lossy().into_owned(),
            "--workdir".into(),
            tmp.join("pf_ok_wd").to_string_lossy().into_owned(),
            "--timeout".into(),
            "10".into(),
            "--preflight".into(),
            root.join("preflight/good-stamp.json")
                .to_string_lossy()
                .into_owned(),
        ],
        &repo_root(),
        &[],
    );
    assert_eq!(
        preflight_ok.status.code(),
        Some(0),
        "{}",
        stderr(&preflight_ok)
    );
    let got_pf_out = stdout(&preflight_ok)
        .replace(&pf_out.to_string_lossy().into_owned(), "<OUT>")
        .replace(&root.to_string_lossy().into_owned(), "<ROOT>");
    assert_eq!(
        got_pf_out,
        fs::read_to_string(expected.join("preflight_ok.out")).unwrap()
    );
    assert_eq!(
        stderr(&preflight_ok),
        fs::read_to_string(expected.join("preflight_ok.err")).unwrap()
    );
    let preflight_stale = run_in(
        bin,
        &[
            "--manifest".into(),
            root.join("manifest.json").to_string_lossy().into_owned(),
            "--compiler".into(),
            compiler.clone(),
            "--out".into(),
            tmp.join("pf_stale.csv").to_string_lossy().into_owned(),
            "--workdir".into(),
            tmp.join("pf_stale_wd").to_string_lossy().into_owned(),
            "--preflight".into(),
            root.join("preflight/stale-stamp.json")
                .to_string_lossy()
                .into_owned(),
        ],
        &repo_root(),
        &[],
    );
    assert_eq!(preflight_stale.status.code(), Some(2));
    assert_eq!(
        stderr(&preflight_stale).replace(&root.to_string_lossy().into_owned(), "<ROOT>"),
        fs::read_to_string(expected.join("preflight_stale.err")).unwrap()
    );

    // Construction-path exclusion refusal: rc 3.
    let leak_wd = tmp.join("leakwd");
    fs::create_dir_all(leak_wd.join("proofs")).unwrap();
    fs::write(leak_wd.join("proofs/ok.ml"), "let x = 1\n").unwrap();
    let exclusion = run_in(
        bin,
        &[
            "--manifest".into(),
            root.join("manifest.json").to_string_lossy().into_owned(),
            "--compiler".into(),
            compiler,
            "--out".into(),
            tmp.join("leak.csv").to_string_lossy().into_owned(),
            "--workdir".into(),
            leak_wd.to_string_lossy().into_owned(),
        ],
        &repo_root(),
        &[],
    );
    assert_eq!(exclusion.status.code(), Some(3));
    let normalized_err = stderr(&exclusion)
        .replace(&leak_wd.to_string_lossy().into_owned(), "<WORK>")
        .replace(&root.to_string_lossy().into_owned(), "<ROOT>");
    assert_eq!(
        normalized_err,
        fs::read_to_string(expected.join("exclusion.err")).unwrap()
    );
    let _ = fs::remove_dir_all(&tmp);
}

// ---------------------------------------------------------------------------
// profile_sealed_check
// ---------------------------------------------------------------------------

#[test]
fn profile_sealed_check_parse_and_instrumentation_parity() {
    let bin = env!("CARGO_BIN_EXE_profile_sealed_check");
    let base = fixtures().join("profile_sealed_check");
    let expected = base.join("expected");
    let tmp = temp_dir("profile");
    let work = tmp.join("parse_workdir");
    copy_dir(&base.join("parse_workdir"), &work);
    let result = run_in(
        bin,
        &[
            "--parse-only".into(),
            "--workdir".into(),
            work.to_string_lossy().into_owned(),
        ],
        &repo_root(),
        &[],
    );
    assert_eq!(
        result.status.code(),
        Some(
            fs::read_to_string(expected.join("parse.rc"))
                .unwrap()
                .trim()
                .parse()
                .unwrap()
        ),
        "{}",
        stderr(&result)
    );
    let work_str = work.to_string_lossy().into_owned();
    let normalized_stdout = stdout(&result).replace(&work_str, "<WORKDIR>");
    assert_eq!(
        normalized_stdout,
        fs::read_to_string(expected.join("parse.out")).unwrap()
    );
    assert_eq!(
        stderr(&result),
        fs::read_to_string(expected.join("parse.err")).unwrap()
    );
    assert_eq!(
        fs::read(work.join("profile-report.json")).unwrap(),
        fs::read(expected.join("profile-report.json")).unwrap(),
        "profile report JSON parity"
    );

    let instr = tmp.join("instr");
    let result = run_in(
        bin,
        &[
            "--check-instrumentation".into(),
            "--workdir".into(),
            instr.to_string_lossy().into_owned(),
        ],
        &repo_root(),
        &[],
    );
    assert_eq!(
        result.status.code(),
        Some(
            fs::read_to_string(expected.join("instrumentation.rc"))
                .unwrap()
                .trim()
                .parse()
                .unwrap()
        ),
        "{}",
        stderr(&result)
    );
    assert_eq!(
        stdout(&result),
        fs::read_to_string(expected.join("instrumentation.out")).unwrap()
    );
    assert_eq!(
        stderr(&result),
        fs::read_to_string(expected.join("instrumentation.err")).unwrap()
    );
    for name in [
        "instrumentation-check.json",
        "profile_answer.preview.tactic",
        "tek_probe.preview.ml",
    ] {
        assert_eq!(
            fs::read(instr.join(name)).unwrap(),
            fs::read(expected.join(name)).unwrap(),
            "{name} parity"
        );
    }
    let _ = fs::remove_dir_all(&tmp);
}

// ---------------------------------------------------------------------------
// self_containment_replay
// ---------------------------------------------------------------------------

fn normalize_scr_report(doc: &PValue) -> PValue {
    let mut norm = doc.clone();
    if let Some(PValue::Obj(env)) = norm.get_mut("environment") {
        for (key, value) in env.iter_mut() {
            if key == "free_g_before" || key == "free_g_after" {
                *value = PValue::Arr(vec![PValue::Str("<FREE>".into())]);
            } else if key == "available_g_before" || key == "available_g_after" {
                *value = PValue::Str("<AVAIL>".into());
            }
        }
    }
    norm
}

#[test]
fn self_containment_replay_fixture_and_real_check_parity() {
    let base = fixtures().join("self_containment_replay");
    let expected = base.join("expected");
    let tmp = temp_dir("scr");
    let root = tmp.join("root");
    copy_dir(&base.join("root"), &root);
    let paths = scr::ReplayPaths::from_root(&root);
    let doc = scr::build_report(&paths, &[], "16G", 1800, None).expect("build report");
    let norm = normalize_scr_report(&doc);
    let got_json = format!("{}\n", norm.dumps_pretty(1, true, true));
    assert_eq!(
        got_json,
        fs::read_to_string(expected.join("report.norm.json")).unwrap(),
        "normalized report JSON parity"
    );
    let got_md = scr::render_markdown(&doc);
    assert_eq!(
        got_md,
        fs::read_to_string(expected.join("report.md")).unwrap(),
        "markdown parity"
    );
    fs::write(
        &paths.report_json,
        format!("{}\n", doc.dumps_pretty(1, true, true)),
    )
    .unwrap();
    fs::write(&paths.report_md, &got_md).unwrap();
    assert_eq!(
        scr::check_committed(&paths),
        fs::read_to_string(expected.join("check.rc"))
            .unwrap()
            .trim()
            .parse::<i32>()
            .unwrap(),
        "fixture check_committed parity"
    );

    // Unknown replay task is refused before any capture run.
    let err = scr::build_report(&paths, &["arm.demo.NOPE".into()], "16G", 1800, None)
        .expect_err("unknown task must error");
    assert_eq!(
        err,
        "self_containment_replay: not an accepted row: arm.demo.NOPE"
    );

    // Real repository read-only `--check` output matches the Python recording.
    let bin = env!("CARGO_BIN_EXE_self_containment_replay");
    let result = run_in(bin, &["--check".into()], &repo_root(), &[]);
    assert_eq!(
        result.status.code(),
        Some(
            fs::read_to_string(expected.join("real_check.rc"))
                .unwrap()
                .trim()
                .parse()
                .unwrap()
        ),
        "{}",
        stderr(&result)
    );
    assert_eq!(
        stdout(&result),
        fs::read_to_string(expected.join("real_check.out")).unwrap()
    );
    assert_eq!(
        stderr(&result),
        fs::read_to_string(expected.join("real_check.err")).unwrap()
    );
    let _ = fs::remove_dir_all(&tmp);
}

// ---------------------------------------------------------------------------
// template_provenance
// ---------------------------------------------------------------------------

fn git_fixture_commit(root: &Path) -> String {
    let envs = [
        ("GIT_AUTHOR_DATE", "2000-01-01T00:00:00 +0000"),
        ("GIT_COMMITTER_DATE", "2000-01-01T00:00:00 +0000"),
        ("GIT_AUTHOR_NAME", "Fixture"),
        ("GIT_AUTHOR_EMAIL", "fixture@example.invalid"),
        ("GIT_COMMITTER_NAME", "Fixture"),
        ("GIT_COMMITTER_EMAIL", "fixture@example.invalid"),
    ];
    for args in [
        vec!["init", "-q"],
        vec!["add", "-A"],
        vec!["commit", "-q", "--no-verify", "-m", "fixture base"],
    ] {
        let mut command = Command::new("git");
        command.args(&args).current_dir(root);
        for (key, value) in envs {
            command.env(key, value);
        }
        let output = command.output().expect("run git");
        assert!(
            output.status.success(),
            "git {:?} failed: {}",
            args,
            String::from_utf8_lossy(&output.stderr)
        );
    }
    let mut command = Command::new("git");
    command.args(["rev-parse", "HEAD"]).current_dir(root);
    for (key, value) in envs {
        command.env(key, value);
    }
    let output = command.output().expect("rev-parse");
    assert!(output.status.success());
    String::from_utf8_lossy(&output.stdout).trim().to_string()
}

#[test]
fn template_provenance_real_repo_outputs_and_fixture_workflow() {
    // Real committed repository: map/rows outputs are byte-identical to the
    // Python-generated committed reports (hashes recorded in the fixture).
    let root = repo_root();
    let map_doc = tp::build_map(&root).expect("build_map");
    let rows_doc = tp::build_rows(&root, &map_doc).expect("build_rows");
    let mut map_doc = map_doc;
    tp::finalize_map(&mut map_doc, &rows_doc);
    let map_json = tp::render_json_sorted(&map_doc);
    let map_md = tp::render_map_md(&map_doc);
    let rows_json = tp::render_json_sorted(&rows_doc);
    let rows_md = tp::render_rows_md(&rows_doc);
    let expected_hashes_rel = "template_provenance/expected/real_repo_hashes.json";
    let hashes_text = fixture_text(expected_hashes_rel);
    let hashes = tekmerion::tools::py_json::parse(
        &hashes_text,
        tekmerion::tools::py_json::ParseOptions::relaxed(),
    )
    .unwrap();
    let hash_of = |key: &str| -> String {
        hashes
            .get(key)
            .and_then(tekmerion::tools::py_json::J::as_str)
            .unwrap()
            .to_string()
    };
    assert_eq!(sha256::hex(map_json.as_bytes()), hash_of("map_json"));
    assert_eq!(sha256::hex(map_md.as_bytes()), hash_of("map_md"));
    assert_eq!(sha256::hex(rows_json.as_bytes()), hash_of("rows_json"));
    assert_eq!(sha256::hex(rows_md.as_bytes()), hash_of("rows_md"));
    assert_eq!(
        map_json.as_bytes(),
        fs::read(root.join(tp::MAP_JSON_REL)).unwrap().as_slice()
    );
    assert_eq!(
        map_md.as_bytes(),
        fs::read(root.join(tp::MAP_MD_REL)).unwrap().as_slice()
    );
    assert_eq!(
        rows_json.as_bytes(),
        fs::read(root.join(tp::ROWS_JSON_REL)).unwrap().as_slice()
    );
    assert_eq!(
        rows_md.as_bytes(),
        fs::read(root.join(tp::ROWS_MD_REL)).unwrap().as_slice()
    );

    // Compact deterministic fixture: apply-tags -> write -> check.
    let bin = env!("CARGO_BIN_EXE_template_provenance");
    let base = fixtures().join("template_provenance");
    let expected = base.join("expected");
    let tmp = temp_dir("tp");
    let work = tmp.join("root");
    copy_dir(&base.join("root"), &work);
    let commit = git_fixture_commit(&work);
    assert_eq!(
        commit,
        fs::read_to_string(expected.join("base_commit.txt"))
            .unwrap()
            .trim()
    );

    let apply = run_in(
        bin,
        &[
            "--root".into(),
            work.to_string_lossy().into_owned(),
            "--apply-tags".into(),
        ],
        &repo_root(),
        &[],
    );
    assert_eq!(apply.status.code(), Some(0), "{}", stderr(&apply));
    assert_eq!(
        stdout(&apply),
        fs::read_to_string(expected.join("apply_tags.out")).unwrap()
    );
    assert_eq!(
        stderr(&apply),
        fs::read_to_string(expected.join("apply_tags.err")).unwrap()
    );
    let tagged_hashes = tekmerion::tools::py_json::parse(
        &fs::read_to_string(expected.join("tagged_hashes.json")).unwrap(),
        tekmerion::tools::py_json::ParseOptions::relaxed(),
    )
    .unwrap();
    for rel in tp::TAG_FILES {
        let got = sha256::hex_file(&work.join(rel)).unwrap();
        let want = tagged_hashes
            .get(rel)
            .and_then(tekmerion::tools::py_json::J::as_str)
            .unwrap();
        assert_eq!(got, want, "tagged source hash for {rel}");
    }

    fs::copy(
        expected.join("current-emission.csv"),
        work.join(tp::CURRENT_EMISSION_REL),
    )
    .unwrap();

    let write = run_in(
        bin,
        &[
            "--root".into(),
            work.to_string_lossy().into_owned(),
            "--write".into(),
        ],
        &repo_root(),
        &[],
    );
    assert_eq!(write.status.code(), Some(0), "{}", stderr(&write));
    assert_eq!(
        stdout(&write),
        fs::read_to_string(expected.join("write.out")).unwrap()
    );
    assert_eq!(
        stderr(&write),
        fs::read_to_string(expected.join("write.err")).unwrap()
    );
    let write_files = [
        tp::MAP_JSON_REL,
        tp::MAP_MD_REL,
        tp::ROWS_JSON_REL,
        tp::ROWS_MD_REL,
        tp::HAND_CHOICES_REL,
        "research/axis-a/construction-records/x86.bignum_madd.BIGNUM_MADD_CORRECT.construction.json",
    ];
    for rel in write_files {
        assert_eq!(
            fs::read(work.join(rel)).unwrap(),
            fs::read(expected.join("write").join(rel)).unwrap(),
            "written fixture parity for {rel}"
        );
    }

    let check = run_in(
        bin,
        &[
            "--root".into(),
            work.to_string_lossy().into_owned(),
            "--check".into(),
        ],
        &repo_root(),
        &[],
    );
    assert_eq!(check.status.code(), Some(0), "{}", stderr(&check));
    assert_eq!(
        stdout(&check),
        fs::read_to_string(expected.join("check.out")).unwrap()
    );
    assert_eq!(
        stderr(&check),
        fs::read_to_string(expected.join("check.err")).unwrap()
    );

    // Stale report refusal.
    let map_md_path = work.join(tp::MAP_MD_REL);
    let mut tampered = fs::read_to_string(&map_md_path).unwrap();
    tampered.push_str("tampered\n");
    fs::write(&map_md_path, tampered).unwrap();
    let check_stale = run_in(
        bin,
        &[
            "--root".into(),
            work.to_string_lossy().into_owned(),
            "--check".into(),
        ],
        &repo_root(),
        &[],
    );
    assert_eq!(check_stale.status.code(), Some(1));
    assert!(
        stderr(&check_stale).contains("stale report research/axis-a/template-provenance.md"),
        "stderr: {}",
        stderr(&check_stale)
    );
    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn template_provenance_helper_detection_parity() {
    let (refs, defs) =
        tp::helpers_in("let mmlemma_comm = prove(`!x. x`, let swlemma = prove(`!x. x`, mmlemma)");
    assert_eq!(refs, vec!["mmlemma", "mmlemma_comm", "swlemma"]);
    assert_eq!(defs, vec!["mmlemma_comm", "swlemma"]);
    let (summary, legacy) =
        tp::exposure_summary(&["pre-lock-unknown".into(), "consulted-proof-derived".into()]);
    assert_eq!(summary, "mixed");
    assert_eq!(legacy, "development-exposed");
}
