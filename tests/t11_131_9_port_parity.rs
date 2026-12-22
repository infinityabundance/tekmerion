//! T11.131.9 tests: deterministic native-derived port parity matrix.
//! Native Rust only; no Python runtime, no network, bounded temporary fixtures.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

use tekmerion::tools::json::{self, Json};
use tekmerion::tools::port_acceptance::{
    check_acceptance, write_acceptance, MATRIX_JSON_PATH as ACCEPTANCE_JSON_PATH,
};
use tekmerion::tools::port_parity::{
    analyze, check_matrix, write_matrix, CLASS_BYTE_IDENTICAL, CLASS_FIXTURE_MATCH,
    CLASS_FROZEN_ORACLE_REPLAY, CLASS_NOT_RECORDED, CLASS_PARTIAL_LIMIT, CLASS_STRUCTURAL_ONLY,
    CLASS_TIMING_NORMALISED, MATRIX_JSON_PATH, MATRIX_MD_PATH,
};
use tekmerion::tools::schema_conformance;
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
            "tekmerion-t11-131-9-{label}-{}-{}",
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
    bytes: u64,
    lines: u64,
) -> Json {
    Json::object([
        ("path", Json::Str(path.to_string())),
        ("status", Json::Str(status.to_string())),
        ("subsystem", Json::Str("fixture".to_string())),
        ("phase", Json::Str("T11.131.7".to_string())),
        ("priority", Json::Str("P1".to_string())),
        ("category", Json::Str("tools".to_string())),
        ("interface", Json::Str("cli".to_string())),
        ("lines", Json::UInt(lines)),
        ("bytes", Json::UInt(bytes)),
        ("sha256", Json::Str(sha256::hex(notes.as_bytes()))),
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
    // Only the frozen oracle remains as a Python file on disk; retired files
    // exist historically in the inventory/ledger only.
    write_file(&root, "tools/alpha.py", "print('alpha')\n");
    for owner in [
        "src/tools/alpha.rs",
        "src/bin/alpha.rs",
        "src/tools/beta.rs",
        "src/bin/beta.rs",
        "src/tools/gamma.rs",
        "src/tools/delta.rs",
        "src/tools/epsilon.rs",
        "src/tools/theta.rs",
        "tests/t11_fixture_delta.rs",
    ] {
        write_file(&root, owner, "pub fn fixture() -> u8 { 1 }\n");
    }
    let receipt = "research/receipts/t11_131_9a-fixture.md";
    write_file(
        &root,
        receipt,
        "| source | owner | parity |\n|---|---|---|\n| `tools/alpha.py` | `src/tools/alpha.rs` | frozen oracle replay |\n| `tools/beta.py` | `src/tools/beta.rs` | recorded fixtures match byte-for-byte; refusal and exit code 2 tested; deterministic output |\n| `tools/gamma.py` | `src/tools/gamma.rs` | recorded fixtures match after normalising timestamps |\n| `tools/delta.py` | `src/tools/delta.rs` | recorded fixtures match |\n| `tools/epsilon.py` | `src/tools/epsilon.rs` | fixture matches; not run in bounded tests |\n| `tests/test_delta.py` | `tests/t11_fixture_delta.rs` | ported test port |\n",
    );
    let alpha_notes = "port: frozen reference oracle; recorded fixtures match; refusal tested.";
    let beta_notes =
        "port: recorded fixtures match byte-for-byte; refusal and exit code 2 tested; deterministic output.";
    let gamma_notes = "port: recorded fixtures match after normalising timestamps; refusal tested.";
    let delta_notes = "port: recorded fixtures match; refusal tested.";
    let test_notes = "ported to tests/t11_fixture_delta.rs (3 tests); refusal tested.";
    let epsilon_notes = "port: fixture matches; not run in bounded tests.";
    let theta_notes = "port: native only, no recorded comparison.";
    let receipt_opt = Some(receipt);
    let files = vec![
        inv_entry(
            "tools/alpha.py",
            "ported",
            "src/tools/alpha.rs",
            receipt_opt,
            alpha_notes,
            &[],
            15,
            1,
        ),
        inv_entry(
            "tools/beta.py",
            "retired",
            "src/tools/beta.rs",
            receipt_opt,
            beta_notes,
            &[],
            12,
            1,
        ),
        inv_entry(
            "tools/gamma.py",
            "retired",
            "src/tools/gamma.rs",
            receipt_opt,
            gamma_notes,
            &[],
            12,
            1,
        ),
        inv_entry(
            "tools/delta.py",
            "retired",
            "src/tools/delta.rs",
            receipt_opt,
            delta_notes,
            &[],
            12,
            1,
        ),
        inv_entry(
            "tools/epsilon.py",
            "retired",
            "src/tools/epsilon.rs",
            receipt_opt,
            epsilon_notes,
            &[],
            12,
            1,
        ),
        inv_entry(
            "tests/test_delta.py",
            "retired",
            "tests/t11_fixture_delta.rs",
            receipt_opt,
            test_notes,
            &[],
            12,
            1,
        ),
        inv_entry(
            "tools/theta.py",
            "retired",
            "src/tools/theta.rs",
            Some("research/receipts/t11_131_9a-missing.md"),
            theta_notes,
            &[],
            12,
            1,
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
    for (path, status, notes, receipt_path) in [
        ("tools/alpha.py", "ported", alpha_notes, receipt),
        ("tools/beta.py", "retired", beta_notes, receipt),
        ("tools/gamma.py", "retired", gamma_notes, receipt),
        ("tools/delta.py", "retired", delta_notes, receipt),
        ("tools/epsilon.py", "retired", epsilon_notes, receipt),
        ("tests/test_delta.py", "retired", test_notes, receipt),
        (
            "tools/theta.py",
            "retired",
            theta_notes,
            "research/receipts/t11_131_9a-missing.md",
        ),
    ] {
        overrides_map.insert(
            path.to_string(),
            Json::object([
                ("status", Json::Str(status.to_string())),
                ("receipt", Json::Str(receipt_path.to_string())),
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
    let replay = Json::object([
        (
            "schema",
            Json::Str("tekmerion.oracle-parity-replay/1".to_string()),
        ),
        (
            "summary",
            Json::object([
                ("cases_total", Json::UInt(1)),
                ("cases_passed", Json::UInt(1)),
                ("cases_failed", Json::UInt(0)),
                ("byte_identical_cases", Json::UInt(1)),
                ("decision_canonical_cases", Json::UInt(0)),
            ]),
        ),
        (
            "cases",
            Json::Arr(vec![Json::object([
                ("name", Json::Str("alpha".to_string())),
                ("status", Json::Str("pass".to_string())),
                ("kind", Json::Str("byte-identical".to_string())),
                (
                    "oracle",
                    Json::object([
                        ("path", Json::Str("tools/alpha.py".to_string())),
                        ("sha256", Json::Str(sha256::hex(&alpha_bytes))),
                    ]),
                ),
            ])]),
        ),
    ]);
    write_file(
        &root,
        "research/receipts/t11_131_9-measurements/oracle_parity_replay.json",
        &format!("{}\n", json::encode_pretty(&replay, 2)),
    );
    let benchmark = Json::object([
        (
            "schema",
            Json::Str("tekmerion.consolidated-benchmark/1".to_string()),
        ),
        ("task", Json::Str("T11.132.7".to_string())),
        (
            "workloads",
            Json::Arr(vec![Json::object([
                ("id", Json::Str("beta".to_string())),
                (
                    "native",
                    Json::object([
                        ("owner", Json::Str("src/tools/beta.rs".to_string())),
                        ("binary", Json::Str("src/bin/beta.rs".to_string())),
                    ]),
                ),
                (
                    "equivalence",
                    Json::object([
                        ("matched", Json::Bool(true)),
                        ("byte_identical", Json::Bool(true)),
                        ("canonical_decision_equal", Json::Null),
                    ]),
                ),
                (
                    "summary",
                    Json::object([
                        (
                            "python",
                            Json::object([(
                                "warm",
                                Json::object([("median_ms", Json::Num(40.0))]),
                            )]),
                        ),
                        (
                            "native",
                            Json::object([
                                ("iterations", Json::UInt(3)),
                                ("warm", Json::object([("median_ms", Json::Num(20.0))])),
                            ]),
                        ),
                    ]),
                ),
            ])]),
        ),
        ("excluded", Json::Arr(Vec::new())),
    ]);
    write_file(
        &root,
        "research/receipts/t11_132_7-consolidated-benchmark.json",
        &format!("{}\n", json::encode_pretty(&benchmark, 2)),
    );

    // The acceptance matrix must be current before port_parity reads it.
    write_acceptance(&root).expect("write fixture acceptance matrix");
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

fn parity_class(row: &Json) -> &str {
    row.get("parity_class").and_then(Json::as_str).unwrap()
}

fn validate_schema(value: &Json) {
    let path = repo_root().join("schemas/tekmerion.port-parity.v1.json");
    schema_validate::validate_file(&path, value).unwrap_or_else(|errors| {
        panic!(
            "port-parity schema validation failed: {errors:?}\n{}",
            json::encode(value)
        )
    });
}

#[test]
fn fixture_parity_classes_are_honest_deterministic_and_schema_valid() {
    let f = fixture();
    let first = analyze(&f.root).expect("analyze fixture");
    let second = analyze(&f.root).expect("analyze fixture again");
    assert_eq!(
        json::encode_pretty(&first, 2),
        json::encode_pretty(&second, 2),
        "fixture generation must be deterministic"
    );
    validate_schema(&first);

    let alpha = row(&first, "tools/alpha.py");
    assert_eq!(parity_class(alpha), CLASS_FROZEN_ORACLE_REPLAY);
    assert_eq!(
        alpha
            .get("frozen_oracle_parity")
            .and_then(|f| f.get("replay_cases"))
            .and_then(Json::as_u64),
        Some(1)
    );

    let beta = row(&first, "tools/beta.py");
    assert_eq!(parity_class(beta), CLASS_BYTE_IDENTICAL);
    assert_eq!(
        beta.get("benchmark")
            .and_then(|b| b.get("status"))
            .and_then(Json::as_str),
        Some("matched-byte-identical")
    );
    assert_eq!(
        beta.get("deterministic_ordering")
            .and_then(|g| g.get("recorded"))
            .and_then(Json::as_bool),
        Some(true)
    );
    assert_eq!(
        beta.get("refusal_class")
            .and_then(|g| g.get("recorded"))
            .and_then(Json::as_bool),
        Some(true)
    );
    assert_eq!(
        beta.get("exit_code")
            .and_then(|g| g.get("recorded"))
            .and_then(Json::as_bool),
        Some(true)
    );

    assert_eq!(
        parity_class(row(&first, "tools/gamma.py")),
        CLASS_TIMING_NORMALISED
    );
    assert_eq!(
        parity_class(row(&first, "tools/delta.py")),
        CLASS_FIXTURE_MATCH
    );
    assert_eq!(
        parity_class(row(&first, "tests/test_delta.py")),
        CLASS_STRUCTURAL_ONLY
    );
    assert_eq!(
        parity_class(row(&first, "tools/epsilon.py")),
        CLASS_PARTIAL_LIMIT
    );
    assert_eq!(
        parity_class(row(&first, "tools/theta.py")),
        CLASS_NOT_RECORDED
    );

    let counts = first.get("counts").unwrap();
    assert_eq!(
        counts.get("inventory_files").and_then(Json::as_u64),
        Some(7)
    );
    assert_eq!(counts.get("ported").and_then(Json::as_u64), Some(1));
    assert_eq!(counts.get("retired").and_then(Json::as_u64), Some(6));
    assert_eq!(counts.get("frozen_oracles").and_then(Json::as_u64), Some(1));
    let class_counts = counts
        .get("parity_class_counts")
        .and_then(Json::as_obj)
        .unwrap();
    let total: u64 = class_counts.values().filter_map(Json::as_u64).sum();
    assert_eq!(total, 7);
    let bench = first.get("benchmark_parity").unwrap();
    assert_eq!(
        bench
            .get("summary")
            .and_then(|s| s.get("matched"))
            .and_then(Json::as_u64),
        Some(1)
    );
    assert_eq!(
        bench
            .get("summary")
            .and_then(|s| s.get("byte_identical"))
            .and_then(Json::as_u64),
        Some(1)
    );

    // Write + check round-trip and stale detection.
    let outcome = write_matrix(&f.root).expect("write fixture parity matrix");
    assert_eq!(outcome.rows, 7);
    assert!(check_matrix(&f.root).ok);
    assert!(f.root.join(MATRIX_JSON_PATH).is_file());
    assert!(f.root.join(MATRIX_MD_PATH).is_file());
    write_file(&f.root, MATRIX_MD_PATH, "tampered\n");
    let tampered = check_matrix(&f.root);
    assert!(!tampered.ok);
    assert!(tampered
        .problems
        .iter()
        .any(|p| p.contains("stale-or-differs")));
    write_matrix(&f.root).expect("rewrite fixture parity matrix");
    assert!(check_matrix(&f.root).ok);

    // Stale acceptance matrix must fail closed.
    write_file(&f.root, ACCEPTANCE_JSON_PATH, "{}\n");
    let err = analyze(&f.root).expect_err("stale acceptance must fail closed");
    assert!(
        err.contains("acceptance matrix is not current"),
        "unexpected error: {err}"
    );
    assert!(write_acceptance(&f.root).is_ok());
    assert!(check_acceptance(&f.root).ok);
    assert!(analyze(&f.root).is_ok());
}

#[test]
fn real_matrix_matches_inventory_acceptance_oracles_benchmark_and_schema() {
    let root = repo_root();
    let output = Command::new(env!("CARGO_BIN_EXE_port_parity"))
        .args(["--root", root.to_str().unwrap(), "--check"])
        .output()
        .expect("run port_parity --check");
    assert!(
        output.status.success(),
        "port_parity --check failed: stdout={} stderr={}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    let first = Command::new(env!("CARGO_BIN_EXE_port_parity"))
        .args(["--root", root.to_str().unwrap(), "--json"])
        .output()
        .expect("run port_parity --json");
    let second = Command::new(env!("CARGO_BIN_EXE_port_parity"))
        .args(["--root", root.to_str().unwrap(), "--json"])
        .output()
        .expect("run port_parity --json");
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

    // No Python runtime: empty PATH/HOME environment still produces identical output.
    let restricted = TempDir::new("no-python");
    let bin = restricted.path().join("bin");
    let home = restricted.path().join("home");
    fs::create_dir_all(&bin).unwrap();
    fs::create_dir_all(&home).unwrap();
    let restricted_out = Command::new(env!("CARGO_BIN_EXE_port_parity"))
        .args(["--root", root.to_str().unwrap(), "--json"])
        .env_clear()
        .env("PATH", &bin)
        .env("HOME", &home)
        .env("TMPDIR", &home)
        .env("LANG", "C")
        .env("LC_ALL", "C")
        .output()
        .expect("run port_parity without Python on PATH");
    assert!(
        restricted_out.status.success(),
        "stderr={}",
        String::from_utf8_lossy(&restricted_out.stderr)
    );
    assert_eq!(
        restricted_out.stdout, committed,
        "runtime must not depend on Python or external commands"
    );

    let doc = json::parse(&committed).expect("parse parity matrix");
    validate_schema(&doc);

    let inventory = json::parse(&fs::read(root.join("research/rust-port-inventory.json")).unwrap())
        .expect("parse inventory");
    let files = inventory.get("files").and_then(Json::as_array).unwrap();
    let acceptance =
        json::parse(&fs::read(root.join(ACCEPTANCE_JSON_PATH)).unwrap()).expect("parse acceptance");
    let acceptance_rows = acceptance.get("rows").and_then(Json::as_array).unwrap();
    let manifest =
        json::parse(&fs::read(root.join("research/rust-oracle-manifest.json")).unwrap()).unwrap();
    let oracles = manifest.get("oracles").and_then(Json::as_array).unwrap();

    let rows = doc.get("rows").and_then(Json::as_array).unwrap();
    let counts = doc.get("counts").unwrap();
    assert_eq!(
        counts.get("inventory_files").and_then(Json::as_u64),
        Some(files.len() as u64)
    );
    assert_eq!(rows.len(), files.len());
    assert_eq!(
        counts.get("acceptance_rows").and_then(Json::as_u64),
        Some(acceptance_rows.len() as u64)
    );
    let ported = files
        .iter()
        .filter(|f| f.get("status").and_then(Json::as_str) == Some("ported"))
        .count() as u64;
    let retired = files
        .iter()
        .filter(|f| f.get("status").and_then(Json::as_str) == Some("retired"))
        .count() as u64;
    assert_eq!(counts.get("ported").and_then(Json::as_u64), Some(ported));
    assert_eq!(counts.get("retired").and_then(Json::as_u64), Some(retired));
    assert_eq!(
        counts.get("pending").and_then(Json::as_u64),
        Some(files.len() as u64 - ported - retired)
    );
    assert_eq!(
        counts.get("frozen_oracles").and_then(Json::as_u64),
        Some(oracles.len() as u64)
    );
    assert_eq!(retired, 293);
    assert_eq!(ported, 29);

    // Recount every parity class from rows and compare with the summary.
    let mut recount: BTreeMap<String, u64> = BTreeMap::new();
    for row in rows {
        let class = row.get("parity_class").and_then(Json::as_str).unwrap_or("");
        *recount.entry(class.to_string()).or_insert(0) += 1;
        let reason = row
            .get("parity_reason")
            .and_then(Json::as_str)
            .unwrap_or("");
        if class == CLASS_BYTE_IDENTICAL {
            assert!(
                reason.contains("recorded byte-level parity"),
                "byte-identical row lacks byte-level reason: {reason}"
            );
            assert!(
                !reason.contains("recorded limit/deferred")
                    && !reason.contains("normalisation (marker"),
                "byte-identical row carries a normalisation/limit reason: {reason}"
            );
        }
    }
    let class_counts = counts
        .get("parity_class_counts")
        .and_then(Json::as_obj)
        .unwrap();
    for (class, value) in class_counts {
        assert_eq!(
            value.as_u64().unwrap_or(0),
            recount.get(class).copied().unwrap_or(0),
            "class count mismatch for {class}"
        );
    }
    assert_eq!(
        recount.values().sum::<u64>(),
        rows.len() as u64,
        "class counts must cover every row"
    );

    // Gate evidence counts are derived from rows.
    let recorded = |field: &str| -> u64 {
        rows.iter()
            .filter(|row| {
                row.get(field)
                    .and_then(|g| g.get("recorded"))
                    .and_then(Json::as_bool)
                    == Some(true)
            })
            .count() as u64
    };
    assert_eq!(
        counts
            .get("deterministic_ordering_recorded")
            .and_then(Json::as_u64),
        Some(recorded("deterministic_ordering"))
    );
    assert_eq!(
        counts.get("refusal_class_recorded").and_then(Json::as_u64),
        Some(recorded("refusal_class"))
    );
    assert_eq!(
        counts.get("exit_code_recorded").and_then(Json::as_u64),
        Some(recorded("exit_code"))
    );

    // Frozen-oracle states and replay/bencmark parity derive from committed evidence.
    let frozen = doc.get("frozen_oracle_parity").unwrap();
    let retained: Vec<&str> = frozen
        .get("retained")
        .and_then(Json::as_array)
        .unwrap()
        .iter()
        .filter_map(Json::as_str)
        .collect();
    assert_eq!(retained.len(), oracles.len());
    for oracle in oracles {
        let path = oracle.get("path").and_then(Json::as_str).unwrap();
        assert!(retained.contains(&path));
        let oracle_row = row(&doc, path);
        assert_eq!(
            oracle_row.get("frozen_oracle").and_then(Json::as_bool),
            Some(true)
        );
        let replay_flag = oracle
            .get("real_repo_replay")
            .and_then(Json::as_bool)
            .unwrap();
        if replay_flag {
            let failed = oracle_row
                .get("frozen_oracle_parity")
                .and_then(|f| f.get("replay_cases_failed"))
                .and_then(Json::as_u64)
                .unwrap_or(0);
            if failed == 0 {
                assert_eq!(parity_class(oracle_row), CLASS_FROZEN_ORACLE_REPLAY);
            } else {
                assert_eq!(parity_class(oracle_row), CLASS_PARTIAL_LIMIT);
            }
        } else {
            assert_eq!(parity_class(oracle_row), CLASS_PARTIAL_LIMIT);
        }
    }
    let replay_doc = json::parse(
        &fs::read(root.join("research/receipts/t11_131_9-measurements/oracle_parity_replay.json"))
            .unwrap(),
    )
    .unwrap();
    let replay_summary = replay_doc.get("summary").unwrap();
    let matrix_replay = frozen.get("replay_summary").unwrap();
    assert_eq!(
        matrix_replay.get("cases_total").and_then(Json::as_u64),
        replay_summary.get("cases_total").and_then(Json::as_u64)
    );
    assert_eq!(
        matrix_replay.get("cases_passed").and_then(Json::as_u64),
        replay_summary.get("cases_passed").and_then(Json::as_u64)
    );
    assert_eq!(
        matrix_replay.get("cases_failed").and_then(Json::as_u64),
        replay_summary.get("cases_failed").and_then(Json::as_u64)
    );
    let committed_bench = json::parse(
        &fs::read(root.join("research/receipts/t11_132_7-consolidated-benchmark.json")).unwrap(),
    )
    .unwrap();
    let workloads = committed_bench
        .get("workloads")
        .and_then(Json::as_array)
        .unwrap();
    let bench_summary = doc
        .get("benchmark_parity")
        .and_then(|b| b.get("summary"))
        .unwrap();
    assert_eq!(
        bench_summary.get("workloads").and_then(Json::as_u64),
        Some(workloads.len() as u64)
    );
    let byte_identical_workloads = workloads
        .iter()
        .filter(|w| {
            w.get("equivalence")
                .and_then(|e| e.get("byte_identical"))
                .and_then(Json::as_bool)
                == Some(true)
        })
        .count() as u64;
    assert_eq!(
        bench_summary.get("byte_identical").and_then(Json::as_u64),
        Some(byte_identical_workloads)
    );

    // Honest gaps are explicit, and the new schema is conformant.
    let gaps = doc.get("gaps").unwrap();
    assert!(
        gaps.get("rust_only_test_ports")
            .and_then(|v| v.get("count"))
            .and_then(Json::as_u64)
            .unwrap_or(0)
            > 0
    );
    assert!(
        gaps.get("rows_without_benchmark_workload")
            .and_then(Json::as_u64)
            .unwrap_or(0)
            > 0
    );
    let conformance = schema_conformance::run_conformance(&root, None);
    assert_eq!(
        conformance.get("ok").and_then(Json::as_bool),
        Some(true),
        "{}",
        json::encode(&conformance)
    );
    assert_eq!(
        conformance.get("breaking_changes").and_then(Json::as_u64),
        Some(0)
    );
}
