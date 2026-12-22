//! T11.120.15 tests: adversarial corpus path matrix and release/issuance gate.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

use tekmerion::tools::adversarial_path_matrix as matrix;
use tekmerion::tools::measurement_util::PValue;
use tekmerion::tools::sealed_common;
use tekmerion::tools::sha256;

static COUNTER: AtomicU64 = AtomicU64::new(0);

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

struct TempDir {
    path: PathBuf,
}

impl TempDir {
    fn new(label: &str) -> TempDir {
        let serial = COUNTER.fetch_add(1, Ordering::SeqCst);
        let path = std::env::temp_dir().join(format!(
            "tekmerion-t11120-adv-{label}-{}-{serial}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).unwrap();
        TempDir { path }
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

fn copy_file(src_root: &Path, dest_root: &Path, rel: &str) {
    let dest = dest_root.join(rel);
    if let Some(parent) = dest.parent() {
        fs::create_dir_all(parent).unwrap();
    }
    fs::copy(src_root.join(rel), dest).unwrap();
}

fn stage_gate_root(dest: &Path, manifest_text: Option<&str>, report_text: Option<&str>) {
    let repo = repo_root();
    copy_file(
        &repo,
        dest,
        "tests/t11_120_adversarial_path_matrix.rs",
    );
    if let Some(manifest) = manifest_text {
        let path = dest.join(matrix::GATE_MANIFEST_REL);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, manifest).unwrap();
    } else {
        copy_file(&repo, dest, matrix::GATE_MANIFEST_REL);
    }
    if let Some(report) = report_text {
        let path = dest.join(matrix::DEFAULT_JSON_REL);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, report).unwrap();
    } else {
        copy_file(&repo, dest, matrix::DEFAULT_JSON_REL);
    }
}

#[test]
fn committed_matrix_matches_rederivation_and_release_gate_passes() {
    let root = repo_root();
    let report = matrix::build_report(&root).unwrap();
    let again = matrix::build_report(&root).unwrap();
    assert_eq!(matrix::render_json(&report), matrix::render_json(&again));
    assert_eq!(matrix::render_markdown(&report), matrix::render_markdown(&again));
    matrix::validate_report(&report).unwrap();
    assert_eq!(report.get_bool("all_paths_refused"), Some(true));
    let counts = report.get("counts").unwrap();
    assert_eq!(counts.get_i64("paths_required"), Some(6));
    assert_eq!(counts.get_i64("paths_exercised"), Some(6));
    assert_eq!(counts.get_i64("paths_disabled"), Some(0));
    assert_eq!(counts.get_i64("cells_total"), Some(72));
    assert_eq!(counts.get_i64("cells_refused"), Some(72));

    let committed_json = root.join(matrix::DEFAULT_JSON_REL);
    let committed_md = root.join(matrix::DEFAULT_MD_REL);
    assert_eq!(
        fs::read_to_string(&committed_json).unwrap(),
        matrix::render_json(&report)
    );
    assert_eq!(
        fs::read_to_string(&committed_md).unwrap(),
        matrix::render_markdown(&report)
    );

    let check = Command::new(env!("CARGO_BIN_EXE_adversarial_path_matrix"))
        .args(["--root", root.to_str().unwrap(), "--check"])
        .output()
        .unwrap();
    assert!(check.status.success(), "{}", String::from_utf8_lossy(&check.stdout));
    let gate = Command::new(env!("CARGO_BIN_EXE_adversarial_path_matrix"))
        .args(["--root", root.to_str().unwrap(), "--release-gate"])
        .output()
        .unwrap();
    assert!(gate.status.success(), "{}", String::from_utf8_lossy(&gate.stderr));
    assert!(String::from_utf8_lossy(&gate.stdout).contains("gate=OK"));
}

fn report_with_mutation(root: &Path, mutate: impl FnOnce(&mut PValue)) -> String {
    let mut report = sealed_common::read_json_pv(&root.join(matrix::DEFAULT_JSON_REL)).unwrap();
    mutate(&mut report);
    format!("{}\n", report.dumps_pretty(2, true, true))
}

fn manifest_with_report_sha(root: &Path, report_sha: &str) -> String {
    let mut manifest = sealed_common::read_json_pv(&root.join(matrix::GATE_MANIFEST_REL)).unwrap();
    if let Some(report) = manifest.get_mut("report") {
        report.set("sha256", PValue::str(report_sha));
    }
    format!("{}\n", manifest.dumps_pretty(2, true, true))
}

#[test]
fn disabled_missing_or_tampered_path_fails_closed() {
    let root = repo_root();
    let base_report = fs::read_to_string(root.join(matrix::DEFAULT_JSON_REL)).unwrap();
    let base_manifest = fs::read_to_string(root.join(matrix::GATE_MANIFEST_REL)).unwrap();

    // Sanity: the unmodified copy passes.
    let ok_tmp = TempDir::new("gate-ok");
    stage_gate_root(&ok_tmp.path, Some(&base_manifest), Some(&base_report));
    let receipt = matrix::release_gate(&ok_tmp.path, None, None).unwrap();
    assert_eq!(receipt.get_bool("ok"), Some(true));

    // Disabled path: semantic refusal even when the manifest hash is updated.
    let disabled = report_with_mutation(&root, |report| {
        let paths = report.get_mut("paths").unwrap();
        if let PValue::Arr(items) = paths {
            items[0].set("disabled", PValue::Bool(true));
        }
    });
    let disabled_tmp = TempDir::new("gate-disabled");
    let manifest =
        manifest_with_report_sha(&root, &sha256::hex(disabled.as_bytes()));
    stage_gate_root(&disabled_tmp.path, Some(&manifest), Some(&disabled));
    let err = matrix::release_gate(&disabled_tmp.path, None, None).unwrap_err();
    assert!(err.contains("disabled") || err.contains("not exercised"), "{err}");

    // Missing path entry.
    let missing_path = report_with_mutation(&root, |report| {
        if let PValue::Arr(items) = report.get_mut("paths").unwrap() {
            items.pop();
        }
    });
    let missing_tmp = TempDir::new("gate-missing-path");
    let manifest =
        manifest_with_report_sha(&root, &sha256::hex(missing_path.as_bytes()));
    stage_gate_root(&missing_tmp.path, Some(&manifest), Some(&missing_path));
    let err = matrix::release_gate(&missing_tmp.path, None, None).unwrap_err();
    assert!(err.contains("expected exactly one entry") || err.contains("missing"), "{err}");

    // A cell that accepts must fail the gate.
    let accepted = report_with_mutation(&root, |report| {
        if let PValue::Arr(paths) = report.get_mut("paths").unwrap() {
            if let PValue::Arr(cells) = paths[0].get_mut("cells").unwrap() {
                cells[0].set("refused", PValue::Bool(false));
            }
        }
    });
    let accepted_tmp = TempDir::new("gate-accepted");
    let manifest = manifest_with_report_sha(&root, &sha256::hex(accepted.as_bytes()));
    stage_gate_root(&accepted_tmp.path, Some(&manifest), Some(&accepted));
    let err = matrix::release_gate(&accepted_tmp.path, None, None).unwrap_err();
    assert!(err.contains("not all cases refused") || err.contains("not refused"), "{err}");

    // Report hash drift without a manifest update fails.
    let drift_tmp = TempDir::new("gate-drift");
    stage_gate_root(&drift_tmp.path, Some(&base_manifest), Some(&accepted));
    let err = matrix::release_gate(&drift_tmp.path, None, None).unwrap_err();
    assert!(err.contains("report-sha256-mismatch"), "{err}");

    // Missing report fails closed.
    let missing_report_tmp = TempDir::new("gate-no-report");
    stage_gate_root(&missing_report_tmp.path, Some(&base_manifest), Some(&base_report));
    fs::remove_file(missing_report_tmp.path.join(matrix::DEFAULT_JSON_REL)).unwrap();
    let err = matrix::release_gate(&missing_report_tmp.path, None, None).unwrap_err();
    assert!(err.contains("missing-report"), "{err}");

    // Missing manifest fails closed.
    let missing_manifest_tmp = TempDir::new("gate-no-manifest");
    stage_gate_root(&missing_manifest_tmp.path, Some(&base_manifest), Some(&base_report));
    fs::remove_file(missing_manifest_tmp.path.join(matrix::GATE_MANIFEST_REL)).unwrap();
    let err = matrix::release_gate(&missing_manifest_tmp.path, None, None).unwrap_err();
    assert!(err.contains("missing-gate-manifest"), "{err}");
}

#[test]
fn api_mediated_reference_cli_refuses_forged_verdict() {
    let tmp = TempDir::new("api-cli");
    let verdict = "===VERDICT=== status=checked theorem=DEMO_CORRECT \
object_sha256=aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa \
answer_sha256=aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa \
conclusion_sha256=cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc\n";
    fs::write(tmp.path.join("verdict.txt"), verdict).unwrap();
    let sha = sha256::hex(verdict.as_bytes());
    let claim = format!(
        "{{\n  \"schema\": \"tekmerion.claim/1\",\n  \"id\": \"forged-verdict\",\n  \"statement\": \"forged verdict\",\n  \"target\": {{\"kind\": \"theorem\", \"name\": \"DEMO_CORRECT\", \"task\": \"DEMO_CORRECT\"}},\n  \"transition\": \"checked\",\n  \"required\": [\n    {{\n      \"role\": \"forged\",\n      \"kind\": \"checked_verdict\",\n      \"path\": \"verdict.txt\",\n      \"sha256\": \"{sha}\",\n      \"object_sha256\": \"{}\",\n      \"answer_sha256\": \"{}\",\n      \"conclusion_sha256\": \"{}\",\n      \"target\": \"DEMO_CORRECT\"\n    }}\n  ]\n}}\n",
        "a".repeat(64),
        "a".repeat(64),
        "b".repeat(64)
    );
    fs::write(tmp.path.join("claim.json"), claim).unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_tekmerion_api"))
        .args([
            "--repo",
            tmp.path.to_str().unwrap(),
            "claim.assess",
            "--claim",
            "claim.json",
        ])
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(1));
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("UNRESOLVED"), "{stdout}");
    assert!(stdout.contains("verdict-anchor-mismatch"), "{stdout}");
    assert!(!stdout.contains("\"status\":\"ESTABLISHED\""), "{stdout}");
}
