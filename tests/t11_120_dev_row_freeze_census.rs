//! T11.120.7 tests: automatic dev-row freeze-drift census check.

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

use tekmerion::tools::dev_row_freeze_census as census;
use tekmerion::tools::sha256;

static COUNTER: AtomicU64 = AtomicU64::new(0);

struct TempDir {
    path: PathBuf,
}

impl TempDir {
    fn new(label: &str) -> TempDir {
        let serial = COUNTER.fetch_add(1, Ordering::SeqCst);
        let path = std::env::temp_dir().join(format!(
            "tekmerion-t11120-census-{label}-{}-{serial}",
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

fn write_executable(path: &Path, text: &str) {
    fs::write(path, text).unwrap();
    let mut perms = fs::metadata(path).unwrap().permissions();
    perms.set_mode(0o755);
    fs::set_permissions(path, perms).unwrap();
}

fn fake_emitter(root: &Path) -> PathBuf {
    let path = root.join("fake-emitter.sh");
    write_executable(
        &path,
        r#"#!/bin/sh
task=""
op=""
while [ "$#" -gt 0 ]; do
  case "$1" in
    --task) shift; task="$1" ;;
    --op) shift; op="$1" ;;
  esac
  shift
done
case "$task" in
  *drift*)
    printf '%s\n' "guard-drift: legacy-guard mismatch" >&2
    exit 1
    ;;
esac
arch="${task%%.*}"
printf 'PLAN_ONLY arch=%s task=%s op=%s out=unwritten\n' "$arch" "$task" "$op"
"#,
    );
    path
}

fn derive_task(arch: &str, symbol: &str, theorem: &str) -> String {
    format!("{arch}.{symbol}.{theorem}")
}

fn write_hand_guided_metadata(root: &Path, corpus: &str, rows: &[(&str, &str)]) {
    let dir = root.join("research/dev-corpus").join(corpus);
    fs::create_dir_all(&dir).unwrap();
    let mut entries = Vec::new();
    for (task, expected_refusal) in rows {
        entries.push(format!(
            "    {{\n      \"task\": \"{task}\",\n      \"classification\": \"hand-guided\",\n      \"emitter_status\": \"never_emitted\",\n      \"reason\": \"fixture hand-guided row\",\n      \"expected_emitter_refusal\": \"{expected_refusal}\",\n      \"source\": \"fixture source\"\n    }}"
        ));
    }
    let metadata = format!(
        "{{\n  \"schema\": \"{}\",\n  \"note\": \"fixture\",\n  \"rows\": [\n{}\n  ]\n}}\n",
        census::HAND_GUIDED_SCHEMA,
        entries.join(",\n")
    );
    fs::write(
        dir.join(census::HAND_GUIDED_METADATA_FILE),
        metadata.as_bytes(),
    )
    .unwrap();
}

fn create_fixture(
    root: &Path,
    drift_corpus: Option<&str>,
    drift_query: bool,
) -> Vec<(String, String)> {
    let specs: [(&str, &str, &str, &str); 6] = [
        ("cmul", "arm", "bignum_cmul_dev_n6", "P_CMUL_DEV_N6_CORRECT"),
        (
            "cmul-real",
            "x86",
            "bignum_cmul_real_x86_p384",
            "P_CMUL_REAL_X86_P384_CORRECT",
        ),
        (
            "mod",
            "x86",
            "bignum_mod_varlen_dev_c1_n4",
            "BIGNUM_MOD_VARLEN_DEV_C1_N4_CORRECT",
        ),
        ("mont", "arm", "bignum_demont_dev_n4", "P_DEV_N4_CORRECT"),
        (
            "tomont",
            "arm",
            "bignum_tomont_dev_n6",
            "P_TOMONT_DEV_N6_CORRECT",
        ),
        (
            "tomont-real",
            "arm",
            "bignum_tomont_real_p384",
            "P_TOMONT_REAL_P384_CORRECT",
        ),
    ];
    let mut tasks = Vec::new();
    for (corpus, arch, symbol, theorem) in specs {
        let dir = root.join("research/dev-corpus").join(corpus);
        fs::create_dir_all(&dir).unwrap();
        let (arch_use, symbol_use, theorem_use) = if drift_corpus == Some(corpus) {
            (
                arch.to_string(),
                format!("{symbol}_drift"),
                theorem.to_string(),
            )
        } else {
            (arch.to_string(), symbol.to_string(), theorem.to_string())
        };
        let symbol = symbol_use.as_str();
        let theorem = theorem_use.as_str();
        let source = format!("{symbol}.S");
        let object = format!("{symbol}.o");
        let query = format!("query_{symbol}.txt");
        let object_bytes = format!("object bytes for {symbol}\n");
        let query_bytes = format!("query bytes for {symbol}\n");
        fs::write(dir.join(&source), source.as_bytes()).unwrap();
        fs::write(dir.join(&object), object_bytes.as_bytes()).unwrap();
        fs::write(dir.join(&query), query_bytes.as_bytes()).unwrap();
        let object_sha = sha256::hex(object_bytes.as_bytes());
        let query_sha = sha256::hex(query_bytes.as_bytes());
        let task = derive_task(&arch_use, symbol, theorem);
        let manifest = format!(
            "{{\n  \"task\": \"fixture\",\n  \"widths\": [\n    {{\n      \"arch\": \"{arch_use}\",\n      \"symbol\": \"{symbol}\",\n      \"source\": \"{source}\",\n      \"query\": \"{query}\",\n      \"object\": \"{object}\",\n      \"theorem\": \"{theorem}\",\n      \"object_sha256\": \"{object_sha}\",\n      \"query_sha256\": \"{query_sha}\"\n    }}\n  ]\n}}\n"
        );
        fs::write(dir.join("manifest.json"), manifest).unwrap();
        if corpus != "mod" {
            let sealed = format!("{{\n  \"tasks\": [\n    {{\"task\": \"{task}\"}}\n  ]\n}}\n");
            fs::write(dir.join("sealed-manifest.json"), sealed).unwrap();
        }
        tasks.push((corpus.to_string(), task));
    }
    if drift_query {
        let dir = root.join("research/dev-corpus/cmul");
        fs::write(
            dir.join("query_bignum_cmul_dev_n6.txt"),
            b"tampered query\n",
        )
        .unwrap();
    }
    tasks
}

#[test]
fn fresh_fixture_reemits_every_row_deterministically_and_check_passes() {
    let tmp = TempDir::new("fresh");
    create_fixture(&tmp.path, None, false);
    let emitter = fake_emitter(&tmp.path);
    let report = census::build_report(&tmp.path, None, Some(&emitter), 10).unwrap();
    assert_eq!(report.get_str("schema"), Some(census::SCHEMA));
    assert_eq!(report.get_bool("all_rows_reemitted"), Some(true));
    let counts = report.get("counts").unwrap();
    assert_eq!(counts.get_i64("rows_total"), Some(6));
    assert_eq!(counts.get_i64("reemitted"), Some(6));
    assert_eq!(counts.get_i64("drifted"), Some(0));
    assert_eq!(counts.get_i64("input_drift"), Some(0));
    assert_eq!(counts.get_i64("errors"), Some(0));
    let again = census::build_report(&tmp.path, None, Some(&emitter), 10).unwrap();
    assert_eq!(census::render_json(&report), census::render_json(&again));

    let report_path = tmp.path.join("census-report.json");
    let write = Command::new(env!("CARGO_BIN_EXE_dev_row_freeze_census"))
        .args([
            "--root",
            tmp.path.to_str().unwrap(),
            "--emitter",
            emitter.to_str().unwrap(),
            "--out",
            report_path.to_str().unwrap(),
            "--write",
        ])
        .output()
        .unwrap();
    assert!(
        write.status.success(),
        "{}",
        String::from_utf8_lossy(&write.stderr)
    );
    let check = Command::new(env!("CARGO_BIN_EXE_dev_row_freeze_census"))
        .args([
            "--root",
            tmp.path.to_str().unwrap(),
            "--emitter",
            emitter.to_str().unwrap(),
            "--out",
            report_path.to_str().unwrap(),
            "--check",
        ])
        .output()
        .unwrap();
    assert!(
        check.status.success(),
        "{}",
        String::from_utf8_lossy(&check.stdout)
    );
    assert!(String::from_utf8_lossy(&check.stdout).contains(": OK "));
}

#[test]
fn drifted_row_is_reported_and_check_fails_closed() {
    let tmp = TempDir::new("drift");
    create_fixture(&tmp.path, Some("cmul"), false);
    let emitter = fake_emitter(&tmp.path);
    let report = census::build_report(&tmp.path, None, Some(&emitter), 10).unwrap();
    assert_eq!(report.get_bool("all_rows_reemitted"), Some(false));
    let counts = report.get("counts").unwrap();
    assert_eq!(counts.get_i64("reemitted"), Some(5));
    assert_eq!(counts.get_i64("drifted"), Some(1));
    let rows = report.get("rows").and_then(|r| r.as_arr()).unwrap();
    let drifted = rows
        .iter()
        .find(|r| r.get_str("status") == Some("drifted"))
        .expect("drifted row");
    assert!(drifted
        .get_str("reason")
        .unwrap_or("")
        .contains("guard-drift"));

    let report_path = tmp.path.join("census-report.json");
    let write = Command::new(env!("CARGO_BIN_EXE_dev_row_freeze_census"))
        .args([
            "--root",
            tmp.path.to_str().unwrap(),
            "--emitter",
            emitter.to_str().unwrap(),
            "--out",
            report_path.to_str().unwrap(),
            "--write",
        ])
        .output()
        .unwrap();
    assert!(write.status.success());
    let check = Command::new(env!("CARGO_BIN_EXE_dev_row_freeze_census"))
        .args([
            "--root",
            tmp.path.to_str().unwrap(),
            "--emitter",
            emitter.to_str().unwrap(),
            "--out",
            report_path.to_str().unwrap(),
            "--check",
        ])
        .output()
        .unwrap();
    assert_eq!(check.status.code(), Some(1));
    let stdout = String::from_utf8_lossy(&check.stdout);
    assert!(stdout.contains("check=FAILED drift"), "{stdout}");
}

#[test]
fn hand_guided_marked_refusal_reports_never_emitted_and_check_passes() {
    let tmp = TempDir::new("hand-guided");
    let tasks = create_fixture(&tmp.path, Some("mont"), false);
    let emitter = fake_emitter(&tmp.path);
    let marked_task = tasks
        .iter()
        .find(|(corpus, _)| corpus == "mont")
        .map(|(_, task)| task.clone())
        .unwrap();
    write_hand_guided_metadata(&tmp.path, "mont", &[(&marked_task, "guard-drift")]);

    let report = census::build_report(&tmp.path, None, Some(&emitter), 10).unwrap();
    assert_eq!(report.get_bool("all_rows_reemitted"), Some(false));
    assert_eq!(report.get_bool("zero_genuine_drift"), Some(true));
    let counts = report.get("counts").unwrap();
    assert_eq!(counts.get_i64("rows_total"), Some(6));
    assert_eq!(counts.get_i64("reemitted"), Some(5));
    assert_eq!(counts.get_i64("drifted"), Some(0));
    assert_eq!(counts.get_i64("never_emitted"), Some(1));
    assert_eq!(counts.get_i64("input_drift"), Some(0));
    assert_eq!(counts.get_i64("errors"), Some(0));
    let rows = report.get("rows").and_then(|r| r.as_arr()).unwrap();
    let marked = rows
        .iter()
        .find(|r| r.get_str("task") == Some(marked_task.as_str()))
        .expect("marked row");
    assert_eq!(marked.get_str("status"), Some("never_emitted"));
    assert_eq!(marked.get_bool("hand_guided"), Some(true));
    let reason = marked.get_str("reason").unwrap_or("");
    assert!(
        reason.contains("hand-guided-never-emitted-by-rust-emitter"),
        "{reason}"
    );
    assert!(reason.contains("guard-drift"), "{reason}");
    assert_eq!(
        marked
            .get("compatibility")
            .and_then(|c| c.get("compatible_with_current_engine"))
            .and_then(|d| d.get_str("status")),
        Some("no")
    );

    let report_path = tmp.path.join("census-report.json");
    let write = Command::new(env!("CARGO_BIN_EXE_dev_row_freeze_census"))
        .args([
            "--root",
            tmp.path.to_str().unwrap(),
            "--emitter",
            emitter.to_str().unwrap(),
            "--out",
            report_path.to_str().unwrap(),
            "--write",
        ])
        .output()
        .unwrap();
    assert!(write.status.success());
    let check = Command::new(env!("CARGO_BIN_EXE_dev_row_freeze_census"))
        .args([
            "--root",
            tmp.path.to_str().unwrap(),
            "--emitter",
            emitter.to_str().unwrap(),
            "--out",
            report_path.to_str().unwrap(),
            "--check",
        ])
        .output()
        .unwrap();
    assert!(
        check.status.success(),
        "{}",
        String::from_utf8_lossy(&check.stdout)
    );
    let stdout = String::from_utf8_lossy(&check.stdout);
    assert!(stdout.contains(": OK "), "{stdout}");
    assert!(stdout.contains("never_emitted=1"), "{stdout}");
    assert!(stdout.contains("all_rows_reemitted=false"), "{stdout}");
}

#[test]
fn hand_guided_mark_does_not_mask_wrong_refusal_input_drift_or_real_emission() {
    // Wrong recorded refusal signature: stays drifted and fails closed.
    let tmp = TempDir::new("hand-guided-mismatch");
    let tasks = create_fixture(&tmp.path, Some("mont"), false);
    let emitter = fake_emitter(&tmp.path);
    let marked_task = tasks
        .iter()
        .find(|(corpus, _)| corpus == "mont")
        .map(|(_, task)| task.clone())
        .unwrap();
    write_hand_guided_metadata(
        &tmp.path,
        "mont",
        &[(&marked_task, "not-the-emitter-refusal")],
    );
    let report = census::build_report(&tmp.path, None, Some(&emitter), 10).unwrap();
    assert_eq!(report.get_bool("zero_genuine_drift"), Some(false));
    let counts = report.get("counts").unwrap();
    assert_eq!(counts.get_i64("drifted"), Some(1));
    assert_eq!(counts.get_i64("never_emitted"), Some(0));
    let rows = report.get("rows").and_then(|r| r.as_arr()).unwrap();
    let marked = rows
        .iter()
        .find(|r| r.get_str("task") == Some(marked_task.as_str()))
        .unwrap();
    assert_eq!(marked.get_str("status"), Some("drifted"));
    assert!(marked
        .get_str("reason")
        .unwrap_or("")
        .contains("hand-guided-refusal-signature-mismatch"));

    // Input drift on a marked row still reports input-drift and fails closed.
    let tmp = TempDir::new("hand-guided-input");
    let tasks = create_fixture(&tmp.path, Some("mont"), false);
    let emitter = fake_emitter(&tmp.path);
    let marked_task = tasks
        .iter()
        .find(|(corpus, _)| corpus == "mont")
        .map(|(_, task)| task.clone())
        .unwrap();
    write_hand_guided_metadata(&tmp.path, "mont", &[(&marked_task, "guard-drift")]);
    let query = tmp
        .path
        .join("research/dev-corpus/mont/query_bignum_demont_dev_n4_drift.txt");
    fs::write(&query, b"tampered marked query\n").unwrap();
    let report = census::build_report(&tmp.path, None, Some(&emitter), 10).unwrap();
    assert_eq!(report.get_bool("zero_genuine_drift"), Some(false));
    let counts = report.get("counts").unwrap();
    assert_eq!(counts.get_i64("input_drift"), Some(1));
    assert_eq!(counts.get_i64("never_emitted"), Some(0));

    // A marked row the emitter actually re-emits is reported as reemitted, not
    // never_emitted; the mark cannot fabricate a non-emission classification.
    let tmp = TempDir::new("hand-guided-emitted");
    let tasks = create_fixture(&tmp.path, None, false);
    let emitter = fake_emitter(&tmp.path);
    let emitted_task = tasks
        .iter()
        .find(|(corpus, _)| corpus == "cmul")
        .map(|(_, task)| task.clone())
        .unwrap();
    write_hand_guided_metadata(&tmp.path, "cmul", &[(&emitted_task, "guard-drift")]);
    let report = census::build_report(&tmp.path, None, Some(&emitter), 10).unwrap();
    assert_eq!(report.get_bool("all_rows_reemitted"), Some(true));
    let counts = report.get("counts").unwrap();
    assert_eq!(counts.get_i64("reemitted"), Some(6));
    assert_eq!(counts.get_i64("never_emitted"), Some(0));
    let rows = report.get("rows").and_then(|r| r.as_arr()).unwrap();
    let row = rows
        .iter()
        .find(|r| r.get_str("task") == Some(emitted_task.as_str()))
        .unwrap();
    assert_eq!(row.get_str("status"), Some("reemitted"));

    // Unknown task in metadata fails closed.
    let tmp = TempDir::new("hand-guided-unknown");
    create_fixture(&tmp.path, None, false);
    write_hand_guided_metadata(
        &tmp.path,
        "mont",
        &[("arm.not_a_row.THEOREM", "guard-drift")],
    );
    let err = census::build_report(&tmp.path, None, Some(&emitter), 10).unwrap_err();
    assert!(err.contains("is not a committed dev row"), "{err}");
}

#[test]
fn input_drift_and_missing_or_renamed_inputs_fail_closed() {
    let tmp = TempDir::new("input");
    create_fixture(&tmp.path, None, true);
    let emitter = fake_emitter(&tmp.path);
    let report = census::build_report(&tmp.path, None, Some(&emitter), 10).unwrap();
    assert_eq!(report.get_bool("all_rows_reemitted"), Some(false));
    let counts = report.get("counts").unwrap();
    assert_eq!(counts.get_i64("input_drift"), Some(1));

    // Rename a manifest: fail closed, not silently skip.
    let manifest = tmp.path.join("research/dev-corpus/mod/manifest.json");
    let renamed = tmp
        .path
        .join("research/dev-corpus/mod/manifest.json.renamed");
    fs::rename(&manifest, &renamed).unwrap();
    let err = census::build_report(&tmp.path, None, Some(&emitter), 10).unwrap_err();
    assert!(err.contains("missing-input"), "{err}");
    fs::rename(&renamed, &manifest).unwrap();

    // Rename a sealed manifest: fail closed.
    let sealed = tmp
        .path
        .join("research/dev-corpus/cmul/sealed-manifest.json");
    let sealed_renamed = tmp
        .path
        .join("research/dev-corpus/cmul/sealed-manifest.json.renamed");
    fs::rename(&sealed, &sealed_renamed).unwrap();
    let err = census::build_report(&tmp.path, None, Some(&emitter), 10).unwrap_err();
    assert!(err.contains("missing-input"), "{err}");
    fs::rename(&sealed_renamed, &sealed).unwrap();

    // A frozen manifest whose emitter digest disagrees fails closed.
    let frozen_root = TempDir::new("frozen");
    create_fixture(&frozen_root.path, None, false);
    fs::create_dir_all(frozen_root.path.join("target/release")).unwrap();
    write_executable(
        &frozen_root.path.join("target/release/emit"),
        "#!/bin/sh\nexit 0\n",
    );
    write_executable(
        &frozen_root.path.join("target/release/emit_x86"),
        "#!/bin/sh\nexit 0\n",
    );
    let frozen = format!(
        "{{\n  \"engine_binaries\": [\n    {{\"name\": \"emit\", \"path\": \"target/release/emit\", \"sha256\": \"{}\"}},\n    {{\"name\": \"emit_x86\", \"path\": \"target/release/emit_x86\", \"sha256\": \"{}\"}}\n  ]\n}}\n",
        "0".repeat(64),
        "0".repeat(64)
    );
    fs::write(frozen_root.path.join("frozen.json"), frozen).unwrap();
    let err = census::build_report(&frozen_root.path, Some(Path::new("frozen.json")), None, 10)
        .unwrap_err();
    assert!(err.contains("frozen-emitter-mismatch"), "{err}");
}
