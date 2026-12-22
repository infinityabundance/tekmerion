//! T11.132.4 tests: migration acceptance/retirement matrix determinism,
//! inventory counts, honest not-recorded criteria and frozen-oracle retention.
//! Native Rust only; no Python runtime.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

use tekmerion::tools::json::{self, Json};
use tekmerion::tools::port_acceptance::{
    analyze, check_acceptance, write_acceptance, MATRIX_JSON_PATH, MATRIX_MD_PATH, RETIRE_FROZEN,
    RETIRE_PENDING_RELATED, RETIRE_PENDING_TEST, RETIRE_READY, RETIRE_RETIRED, STATUS_MET,
    STATUS_NOT_RECORDED, STATUS_PARTIAL,
};
use tekmerion::tools::schema_validate;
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
        let path = std::env::temp_dir().join(format!(
            "tekmerion-t11-132-4-{label}-{}-{}",
            std::process::id(),
            COUNTER.fetch_add(1, Ordering::SeqCst)
        ));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).unwrap();
        TempDir { path }
    }

    fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

fn write_file(root: &Path, rel: &str, text: &str) {
    let path = root.join(rel);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).unwrap();
    }
    fs::write(path, text).unwrap();
}

fn inv_entry(
    path: &str,
    status: &str,
    owner: &str,
    receipt: Option<&str>,
    notes: &str,
    related: &[&str],
) -> Json {
    Json::object([
        ("path", Json::Str(path.to_string())),
        ("status", Json::Str(status.to_string())),
        ("subsystem", Json::Str("fixture".to_string())),
        ("phase", Json::Str("T11.131.7".to_string())),
        ("priority", Json::Str("P1".to_string())),
        ("target_rust_owner", Json::Str(owner.to_string())),
        (
            "receipt",
            receipt
                .map(|r| Json::Str(r.to_string()))
                .unwrap_or(Json::Null),
        ),
        ("notes", Json::Str(notes.to_string())),
        (
            "related_tests",
            Json::Arr(
                related
                    .iter()
                    .map(|t| Json::Str((*t).to_string()))
                    .collect(),
            ),
        ),
    ])
}

struct Fixture {
    _tmp: TempDir,
    root: PathBuf,
}

fn fixture() -> Fixture {
    let tmp = TempDir::new("fixture");
    let root = tmp.path().to_path_buf();
    write_file(&root, "tools/alpha.py", "print('alpha')\n");
    write_file(&root, "tools/beta.py", "print('beta')\n");
    write_file(&root, "tools/gamma.py", "print('gamma')\n");
    write_file(&root, "tools/delta.py", "print('delta')\n");
    write_file(&root, "tests/test_beta.py", "def test_beta(): pass\n");
    write_file(&root, "src/tools/alpha.rs", "pub fn alpha() -> u8 { 1 }\n");
    write_file(&root, "src/bin/alpha.rs", "fn main() {}\n");
    write_file(&root, "src/tools/beta.rs", "pub fn beta() -> u8 { 2 }\n");
    write_file(&root, "src/tools/gamma.rs", "pub fn gamma() -> u8 { 3 }\n");
    write_file(&root, "src/tools/delta.rs", "pub fn delta() -> u8 { 4 }\n");
    write_file(
        &root,
        "tests/delta_tests.rs",
        "use tekmerion::tools::delta;\n#[test]\nfn refusal_is_malformed() { assert_eq!(delta::delta(), 4); }\n",
    );
    write_file(
        &root,
        "research/receipts/t11_131_9a-fixture.md",
        "| source | owner | parity |\n|---|---|---|\n| `tools/alpha.py` | `src/tools/alpha.rs` | recorded fixtures match byte-for-byte; refusal tested |\n| `tools/beta.py` | `src/tools/beta.rs` | recorded fixtures match; refusal tested |\n| `tools/gamma.py` | `src/tools/gamma.rs` | recorded fixtures match; refusal tested |\n| `tools/delta.py` | `src/tools/delta.rs` | recorded fixtures match byte-for-byte; malformed/refusal tested |\n",
    );
    write_file(
        &root,
        "research/receipts/t11_131_9a-measurements/out.txt",
        "measurement placeholder\n",
    );

    let alpha_notes = "port: recorded fixtures match; refusal tested; no Python runtime.";
    let beta_notes = "port: recorded fixtures match; refusal tested; honest gap: not exercised";
    let gamma_notes = "port: recorded fixtures match; refusal tested (normalized fixture)";
    let delta_notes = "port: recorded fixtures match byte-for-byte; malformed/refusal tested";
    let receipt = Some("research/receipts/t11_131_9a-fixture.md");
    let files = vec![
        inv_entry(
            "tools/alpha.py",
            "ported",
            "src/tools/alpha.rs",
            receipt,
            alpha_notes,
            &[],
        ),
        inv_entry(
            "tools/beta.py",
            "ported",
            "src/tools/beta.rs",
            receipt,
            beta_notes,
            &["tests/test_beta.py"],
        ),
        inv_entry(
            "tools/gamma.py",
            "ported",
            "src/tools/gamma.rs",
            receipt,
            gamma_notes,
            &[],
        ),
        inv_entry(
            "tools/delta.py",
            "ported",
            "src/tools/delta.rs",
            receipt,
            delta_notes,
            &[],
        ),
        inv_entry(
            "tests/test_beta.py",
            "pending",
            "tests/test_beta.rs",
            None,
            "Python test suite; port to Rust test or retire when superseded",
            &[],
        ),
    ];
    let inventory = Json::object([
        (
            "schema",
            Json::Str("tekmerion.rust-port-inventory/1".to_string()),
        ),
        ("files", Json::Arr(files)),
    ]);
    write_file(
        &root,
        "research/rust-port-inventory.json",
        &format!("{}\n", json::encode_pretty(&inventory, 2)),
    );

    let mut overrides_map: BTreeMap<String, Json> = BTreeMap::new();
    for (path, owner, notes) in [
        ("tools/alpha.py", "src/tools/alpha.rs", alpha_notes),
        ("tools/beta.py", "src/tools/beta.rs", beta_notes),
        ("tools/gamma.py", "src/tools/gamma.rs", gamma_notes),
        ("tools/delta.py", "src/tools/delta.rs", delta_notes),
    ] {
        let _ = owner;
        overrides_map.insert(
            path.to_string(),
            Json::object([
                ("status", Json::Str("ported".to_string())),
                ("receipt", Json::Str(receipt.unwrap().to_string())),
                ("notes", Json::Str(notes.to_string())),
            ]),
        );
    }
    let overrides = Json::object([
        (
            "schema",
            Json::Str("tekmerion.rust-port-overrides/1".to_string()),
        ),
        ("rules_version", Json::UInt(1)),
        ("no_new_python", Json::Bool(true)),
        ("files", Json::Obj(overrides_map)),
    ]);
    write_file(
        &root,
        "research/rust-port-inventory.overrides.json",
        &format!("{}\n", json::encode_pretty(&overrides, 2)),
    );

    let alpha_bytes = fs::read(root.join("tools/alpha.py")).unwrap();
    let oracle = Json::object([
        ("path", Json::Str("tools/alpha.py".to_string())),
        ("sha256", Json::Str(sha256::hex(&alpha_bytes))),
        ("bytes", Json::UInt(alpha_bytes.len() as u64)),
        ("role", Json::Str("fixture frozen oracle".to_string())),
        (
            "native_counterpart",
            Json::object([
                ("module", Json::Str("src/tools/alpha.rs".to_string())),
                ("binary", Json::Str("src/bin/alpha.rs".to_string())),
            ]),
        ),
        (
            "retention",
            Json::Str("frozen-oracle-permanent".to_string()),
        ),
        ("real_repo_replay", Json::Bool(true)),
        (
            "notes",
            Json::Str("synthetic retention fixture".to_string()),
        ),
    ]);
    let manifest = Json::object([
        (
            "schema",
            Json::Str("tekmerion.rust-oracle-parity/1".to_string()),
        ),
        ("task", Json::Str("T11.132.1-test".to_string())),
        ("title", Json::Str("fixture oracle manifest".to_string())),
        (
            "retention_policy",
            Json::Str("fixture frozen-oracle-permanent retention".to_string()),
        ),
        ("oracles", Json::Arr(vec![oracle])),
    ]);
    write_file(
        &root,
        "research/rust-oracle-manifest.json",
        &format!("{}\n", json::encode_pretty(&manifest, 2)),
    );
    write_file(&root, "tools/run.sh", "#!/bin/sh\necho ok\n");
    Fixture { _tmp: tmp, root }
}

fn row<'a>(doc: &'a Json, path: &str) -> &'a Json {
    doc.get("rows")
        .and_then(Json::as_array)
        .expect("rows")
        .iter()
        .find(|row| row.get("path").and_then(Json::as_str) == Some(path))
        .unwrap_or_else(|| panic!("missing row {path}"))
}

fn criterion_status<'a>(row: &'a Json, id: &str) -> &'a str {
    row.get("criteria")
        .and_then(|c| c.get(id))
        .and_then(|c| c.get("status"))
        .and_then(Json::as_str)
        .unwrap()
}

fn criterion_reason<'a>(row: &'a Json, id: &str) -> &'a str {
    row.get("criteria")
        .and_then(|c| c.get(id))
        .and_then(|c| c.get("reason"))
        .and_then(Json::as_str)
        .unwrap()
}

fn validate_schema(value: &Json) {
    let path = repo_root().join("schemas/tekmerion.port-acceptance.v1.json");
    schema_validate::validate_file(&path, value).unwrap_or_else(|errors| {
        panic!(
            "acceptance schema validation failed: {errors:?}\n{}",
            json::encode(value)
        )
    });
}

#[test]
fn real_matrix_is_schema_valid_deterministic_and_matches_inventory() {
    let root = repo_root();
    let output = Command::new(env!("CARGO_BIN_EXE_port_acceptance"))
        .args(["--root", root.to_str().unwrap(), "--check"])
        .output()
        .expect("run port_acceptance --check");
    assert!(
        output.status.success(),
        "port_acceptance --check failed: stdout={} stderr={}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    let first = Command::new(env!("CARGO_BIN_EXE_port_acceptance"))
        .args(["--root", root.to_str().unwrap(), "--json"])
        .output()
        .expect("run port_acceptance --json");
    let second = Command::new(env!("CARGO_BIN_EXE_port_acceptance"))
        .args(["--root", root.to_str().unwrap(), "--json"])
        .output()
        .expect("run port_acceptance --json");
    assert!(first.status.success());
    assert_eq!(
        first.stdout, second.stdout,
        "generation must be deterministic"
    );
    let committed = fs::read(root.join(MATRIX_JSON_PATH)).unwrap();
    assert_eq!(
        first.stdout, committed,
        "committed matrix must match --json"
    );

    let doc = json::parse(&committed).expect("parse matrix");
    validate_schema(&doc);

    let inventory = json::parse(&fs::read(root.join("research/rust-port-inventory.json")).unwrap())
        .expect("parse inventory");
    let files = inventory.get("files").and_then(Json::as_array).unwrap();
    let actual_ported = files
        .iter()
        .filter(|f| f.get("status").and_then(Json::as_str) == Some("ported"))
        .count() as u64;
    let actual_retired = files
        .iter()
        .filter(|f| f.get("status").and_then(Json::as_str) == Some("retired"))
        .count() as u64;
    let actual_pending = files.len() as u64 - actual_ported - actual_retired;
    let counts = doc.get("counts").unwrap();
    assert_eq!(
        counts.get("inventory_files").and_then(Json::as_u64),
        Some(files.len() as u64)
    );
    assert_eq!(
        counts.get("ported").and_then(Json::as_u64),
        Some(actual_ported)
    );
    assert_eq!(
        counts.get("retired").and_then(Json::as_u64),
        Some(actual_retired)
    );
    assert_eq!(
        counts.get("pending").and_then(Json::as_u64),
        Some(actual_pending)
    );
    assert_eq!(
        counts.get("acceptance_rows").and_then(Json::as_u64),
        Some(files.len() as u64)
    );
    assert_eq!(
        actual_ported, 29,
        "current inventory frozen-oracle/frozen-support ported count"
    );
    assert_eq!(actual_retired, 293, "current inventory retired count");
    assert_eq!(actual_pending, 0, "current inventory pending count");

    let rows = doc.get("rows").and_then(Json::as_array).unwrap();
    assert_eq!(rows.len(), files.len());
    let criteria_sections = counts
        .get("criteria")
        .and_then(|c| c.get("all"))
        .and_then(Json::as_obj)
        .unwrap();
    for (id, counts_obj) in criteria_sections {
        let met = counts_obj.get("met").and_then(Json::as_u64).unwrap();
        let partial = counts_obj.get("partial").and_then(Json::as_u64).unwrap();
        let not_recorded = counts_obj
            .get("not_recorded")
            .and_then(Json::as_u64)
            .unwrap();
        assert_eq!(
            met + partial + not_recorded,
            rows.len() as u64,
            "criterion {id} counts must cover every row"
        );
    }

    // Pending rows are honestly not-recorded for all six criteria, with reasons.
    for row in rows.iter().filter(|row| {
        let status = row.get("status").and_then(Json::as_str);
        status != Some("ported") && status != Some("retired")
    }) {
        for id in [
            "behavioural_parity",
            "adversarial_parity",
            "evidence_parity",
            "runtime_independence",
            "measured_improvement",
            "retirement_state",
        ] {
            assert_eq!(criterion_status(row, id), STATUS_NOT_RECORDED);
            assert!(!criterion_reason(row, id).is_empty());
        }
        assert_eq!(
            row.get("retirement_state").and_then(Json::as_str),
            Some(RETIRE_PENDING_TEST)
        );
    }

    // Retired rows are completed, non-pending and carry the deletion-ledger state.
    let retired_rows: Vec<&Json> = rows
        .iter()
        .filter(|row| row.get("status").and_then(Json::as_str) == Some("retired"))
        .collect();
    assert_eq!(retired_rows.len() as u64, actual_retired);
    for row in &retired_rows {
        assert_eq!(
            row.get("retirement_state").and_then(Json::as_str),
            Some(RETIRE_RETIRED)
        );
        assert_eq!(criterion_status(row, "retirement_state"), STATUS_MET);
        assert!(criterion_reason(row, "retirement_state").contains("deletion ledger"));
    }

    // Frozen oracle retention protection on the real repository.
    let manifest =
        json::parse(&fs::read(root.join("research/rust-oracle-manifest.json")).unwrap()).unwrap();
    let oracles = manifest.get("oracles").and_then(Json::as_array).unwrap();
    let retained: Vec<&str> = doc
        .get("retirement_plan")
        .and_then(|p| p.get("frozen_oracles_retained_permanently"))
        .and_then(Json::as_array)
        .unwrap()
        .iter()
        .filter_map(Json::as_str)
        .collect();
    let ready: Vec<&str> = doc
        .get("retirement_plan")
        .and_then(|p| p.get("ready_for_retirement_after_acceptance"))
        .and_then(Json::as_array)
        .unwrap()
        .iter()
        .filter_map(Json::as_str)
        .collect();
    assert_eq!(retained.len(), oracles.len());
    for oracle in oracles {
        let path = oracle.get("path").and_then(Json::as_str).unwrap();
        assert!(retained.contains(&path), "frozen oracle missing: {path}");
        assert!(
            !ready.contains(&path),
            "frozen oracle listed as ready: {path}"
        );
        let oracle_row = row(&doc, path);
        assert_eq!(
            oracle_row.get("frozen_oracle").and_then(Json::as_bool),
            Some(true)
        );
        assert_eq!(
            oracle_row.get("retirement_state").and_then(Json::as_str),
            Some(RETIRE_FROZEN)
        );
        assert_eq!(criterion_status(oracle_row, "retirement_state"), STATUS_MET);
    }

    // Blockers are derived from real files: pending tests, Python-spawning
    // tests and inline Python exception lines all appear.
    let blockers = doc
        .get("retirement_plan")
        .and_then(|p| p.get("blockers"))
        .unwrap();
    let pending = blockers
        .get("pending_python_tests")
        .and_then(Json::as_array)
        .unwrap();
    assert_eq!(pending.len() as u64, actual_pending);
    let py_tests = blockers
        .get("python_spawning_rust_tests")
        .and_then(Json::as_array)
        .unwrap();
    assert!(
        py_tests.is_empty(),
        "expected no Python-spawning Rust test blockers, got {py_tests:?}"
    );
    let inline = blockers
        .get("inline_python_exceptions")
        .and_then(Json::as_array)
        .unwrap();
    assert!(
        inline.is_empty(),
        "expected no inline Python exception lines, got {inline:?}"
    );
    let gate = doc
        .get("retirement_plan")
        .and_then(|p| p.get("python_runtime_gate"))
        .unwrap();
    assert_eq!(gate.get("ok").and_then(Json::as_bool), Some(true));
    assert_eq!(
        gate.get("exception_lines").and_then(Json::as_u64),
        Some(0),
        "repository python_runtime_gate exceptions must be zero"
    );
}

#[test]
fn fixture_matrix_marks_limits_partial_pending_not_recorded_and_retains_oracle() {
    let f = fixture();
    let first = analyze(&f.root).expect("analyze fixture");
    let second = analyze(&f.root).expect("analyze fixture again");
    assert_eq!(
        json::encode_pretty(&first, 2),
        json::encode_pretty(&second, 2),
        "fixture generation must be deterministic"
    );

    let alpha = row(&first, "tools/alpha.py");
    assert_eq!(
        alpha.get("retirement_state").and_then(Json::as_str),
        Some(RETIRE_FROZEN)
    );
    assert_eq!(criterion_status(alpha, "retirement_state"), STATUS_MET);
    assert_eq!(criterion_status(alpha, "evidence_parity"), STATUS_MET);

    let beta = row(&first, "tools/beta.py");
    assert_eq!(
        beta.get("retirement_state").and_then(Json::as_str),
        Some(RETIRE_PENDING_RELATED)
    );
    assert_eq!(criterion_status(beta, "behavioural_parity"), STATUS_PARTIAL);
    assert!(criterion_reason(beta, "behavioural_parity").contains("not exercised"));
    assert_eq!(criterion_status(beta, "adversarial_parity"), STATUS_PARTIAL);
    assert_eq!(criterion_status(beta, "evidence_parity"), STATUS_PARTIAL);
    assert_eq!(criterion_status(beta, "retirement_state"), STATUS_PARTIAL);

    let gamma = row(&first, "tools/gamma.py");
    assert_ne!(
        gamma.get("retirement_state").and_then(Json::as_str),
        Some(RETIRE_READY),
        "normalized/limited parity must not be promoted to ready"
    );
    assert_eq!(
        criterion_status(gamma, "behavioural_parity"),
        STATUS_PARTIAL
    );

    let delta = row(&first, "tools/delta.py");
    assert_eq!(criterion_status(delta, "behavioural_parity"), STATUS_MET);
    assert_eq!(criterion_status(delta, "adversarial_parity"), STATUS_MET);
    assert_eq!(criterion_status(delta, "evidence_parity"), STATUS_MET);
    assert_eq!(criterion_status(delta, "runtime_independence"), STATUS_MET);
    assert_eq!(
        delta.get("retirement_state").and_then(Json::as_str),
        Some(RETIRE_READY)
    );

    let pending = row(&first, "tests/test_beta.py");
    for id in [
        "behavioural_parity",
        "adversarial_parity",
        "evidence_parity",
        "runtime_independence",
        "measured_improvement",
        "retirement_state",
    ] {
        assert_eq!(criterion_status(pending, id), STATUS_NOT_RECORDED);
    }

    let ready: Vec<&str> = first
        .get("retirement_plan")
        .and_then(|p| p.get("ready_for_retirement_after_acceptance"))
        .and_then(Json::as_array)
        .unwrap()
        .iter()
        .filter_map(Json::as_str)
        .collect();
    assert_eq!(ready, vec!["tools/delta.py"]);
    let retained: Vec<&str> = first
        .get("retirement_plan")
        .and_then(|p| p.get("frozen_oracles_retained_permanently"))
        .and_then(Json::as_array)
        .unwrap()
        .iter()
        .filter_map(Json::as_str)
        .collect();
    assert_eq!(retained, vec!["tools/alpha.py"]);

    validate_schema(&first);

    // Write + check round-trip, then tamper the frozen oracle and require refusal.
    let outcome = write_acceptance(&f.root).expect("write fixture matrix");
    assert_eq!(outcome.rows, 5);
    assert!(check_acceptance(&f.root).ok);
    assert!(f.root.join(MATRIX_JSON_PATH).is_file());
    assert!(f.root.join(MATRIX_MD_PATH).is_file());
    let original = fs::read(f.root.join("tools/alpha.py")).unwrap();
    write_file(&f.root, "tools/alpha.py", "print('ALPHA')\n");
    let err = analyze(&f.root).expect_err("tampered oracle must fail closed");
    assert!(
        err.contains("frozen oracle manifest verification failed"),
        "{err}"
    );
    fs::write(f.root.join("tools/alpha.py"), original).unwrap();
    assert!(analyze(&f.root).is_ok());
}
