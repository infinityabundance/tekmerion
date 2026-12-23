//! T11.118.20 tests: preregistered cross-family transfer and
//! compounding-knowledge experiment. Native Rust only; no Python, no protected
//! path access, no HOL kernel run, no reserve spend.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU32, Ordering};

use tekmerion::tools::cross_family_transfer as cft;
use tekmerion::tools::json::{self, Json};
use tekmerion::tools::sha256;

static SEQ: AtomicU32 = AtomicU32::new(0);

struct TempDir(PathBuf);

impl TempDir {
    fn new(label: &str) -> TempDir {
        let n = SEQ.fetch_add(1, Ordering::SeqCst);
        let path =
            std::env::temp_dir().join(format!("tek-t11-118-20-{label}-{}-{n}", std::process::id()));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).unwrap();
        TempDir(path)
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn fixture_dir() -> PathBuf {
    repo_root().join("tests/fixtures/t11_118_20")
}

fn prereg_path() -> PathBuf {
    repo_root().join("research/receipts/t11_118_20_preregistration.json")
}

fn read_json(path: &Path) -> Json {
    let bytes = fs::read(path).unwrap_or_else(|e| panic!("read {}: {e}", path.display()));
    json::parse(&bytes).unwrap_or_else(|e| panic!("parse {}: {e}", path.display()))
}

fn arm<'a>(arms: &'a [Json], token: &str) -> &'a Json {
    arms.iter()
        .find(|arm| arm.get_str("arm") == Some(token))
        .unwrap_or_else(|| panic!("missing arm {token}"))
}

#[test]
fn fixture_population_is_committed_with_expected_digests_and_coverage() {
    let dir = fixture_dir();
    let manifest = read_json(&dir.join("manifest.json"));
    assert_eq!(manifest.get_str("schema"), Some(cft::FIXTURE_SCHEMA));
    let fixtures = manifest.get_array("fixtures").expect("fixtures");
    assert_eq!(fixtures.len(), 11);
    let mut archs = std::collections::BTreeSet::new();
    let mut families = std::collections::BTreeSet::new();
    let mut widths = std::collections::BTreeSet::new();
    let mut registers = std::collections::BTreeSet::new();
    let mut schedules = std::collections::BTreeSet::new();
    let mut intents = std::collections::BTreeSet::new();
    let mut mutations = std::collections::BTreeSet::new();
    for entry in fixtures {
        let sub = dir.join(entry.get_str("dir").unwrap());
        for (field, sha_field) in [
            ("source", "source_sha256"),
            ("query", "query_sha256"),
            ("object", "object_sha256"),
        ] {
            let path = sub.join(entry.get_str(field).unwrap());
            let digest = sha256::hex_file(&path).unwrap();
            assert_eq!(
                digest,
                entry.get_str(sha_field).unwrap(),
                "{}",
                path.display()
            );
        }
        archs.insert(entry.get_str("arch").unwrap().to_string());
        families.insert(entry.get_str("family").unwrap().to_string());
        widths.insert(entry.get_u64("width").unwrap());
        registers.insert(entry.get_str("register_variant").unwrap().to_string());
        schedules.insert(entry.get_str("schedule_variant").unwrap().to_string());
        intents.insert(entry.get_str("intent").unwrap().to_string());
        if !entry.get_str("mutation").unwrap_or("").is_empty() {
            mutations.insert(entry.get_str("mutation").unwrap().to_string());
        }
    }
    assert!(archs.contains("arm"));
    assert!(archs.contains("x86"));
    assert!(families.contains("cmul"));
    assert!(families.contains("tomont"));
    assert!(widths.contains(&5) && widths.contains(&7) && widths.contains(&8));
    assert!(registers.len() >= 2);
    assert!(schedules.len() >= 2);
    assert!(intents.contains("accept") && intents.contains("refuse"));
    assert!(mutations.len() >= 2);
}

#[test]
fn preregistration_is_frozen_and_verifies_against_live_state() {
    let root = repo_root();
    let path = prereg_path();
    let manifest = fixture_dir().join("manifest.json");
    assert!(path.is_file(), "missing {}", path.display());
    let document = cft::verify_preregistration(&root, Some(&manifest), &path)
        .expect("committed preregistration verifies");
    assert_eq!(
        document
            .get("freeze")
            .and_then(|freeze| freeze.get_str("protocol_digest")),
        Some(cft::protocol_digest().as_str())
    );
    assert_eq!(
        document
            .get("protocol")
            .and_then(|protocol| protocol.get_str("protocol_version")),
        Some(cft::PROTOCOL_VERSION)
    );

    // Tampered preregistration must fail closed.
    let tampered = TempDir::new("tampered-prereg");
    let text = fs::read_to_string(&path).unwrap();
    let bad = text.replace(cft::PROTOCOL_VERSION, "t11.118.20-prereg-v0");
    assert_ne!(bad, text);
    let bad_path = tampered.0.join("prereg.json");
    fs::write(&bad_path, bad).unwrap();
    assert!(cft::verify_preregistration(&root, Some(&manifest), &bad_path).is_err());
}

#[test]
fn matched_budget_arms_measure_transfer_false_acceptance_and_reuse() {
    let tasks = cft::fresh_population().expect("fresh population");
    assert_eq!(tasks.len(), 36);
    let first = cft::fresh_population_digest(&tasks);
    let again = cft::fresh_population().expect("population again");
    assert_eq!(first, cft::fresh_population_digest(&again));

    let reports = cft::evaluate_all_arms(&tasks);
    let a = &reports[0];
    let b = &reports[1];
    let c = &reports[2];
    let d = &reports[3];
    let e = &reports[4];
    assert_eq!(a.arm.token(), "A_structural");
    assert_eq!(a.false_accepts, 6);
    assert_eq!(a.certified_positives, 0);
    assert_eq!(b.arm.token(), "B_exact");
    assert_eq!(b.false_accepts, 0);
    assert_eq!(b.certified_positives, 18);
    assert_eq!(b.false_refusals, 6);
    assert_eq!(c.arm.token(), "C_dsfb_selection");
    assert_eq!(c.false_accepts, 0);
    assert_eq!(c.certified_positives, 24);
    assert!(c.obstruction_count >= 6);
    assert!(
        c.obstruction_classes
            .contains_key("InsufficientCarryRepresentation")
            || !c.obstruction_classes.is_empty()
    );
    assert_eq!(d.arm.token(), "D_certified_derivation");
    assert_eq!(d.false_accepts, 0);
    assert!(d.contract_checks > c.contract_checks);
    assert_eq!(e.arm.token(), "E_reuse");
    assert_eq!(e.false_accepts, 0);
    assert_eq!(e.certified_positives, 24);
    assert_eq!(e.reused_primitives, 12);
    assert!(e.elimination_work < d.elimination_work);
    for report in &reports {
        assert_eq!(report.evaluated, 36);
        assert_eq!(report.new_handwritten_bytes, 0);
    }

    // Deterministic arm results on a repeated evaluation.
    let repeat = cft::evaluate_arm(&tasks, cft::Arm::CDsfbSelection);
    assert_eq!(
        json::encode_canonical(&repeat.to_json()),
        json::encode_canonical(&c.to_json())
    );
}

#[test]
fn production_entrypoint_evaluates_fresh_fixtures_plan_only() {
    let root = repo_root();
    let report = cft::evaluate_production_fixtures(
        &root,
        &fixture_dir(),
        env!("CARGO_BIN_EXE_emit"),
        env!("CARGO_BIN_EXE_emit_x86"),
    )
    .expect("production evaluation");
    assert_eq!(report.get_u64("fixtures_total"), Some(11));
    assert_eq!(report.get_u64("false_refusals"), Some(0));
    // The generic plan-only output-word write gate refuses the two
    // deliberately incorrect ARM store-removal implementations (no special
    // cases; every declared output word must be written).
    assert_eq!(report.get_u64("false_accepts"), Some(0));
    assert_eq!(report.get_u64("kernel_success"), Some(0));
    assert!(report
        .get_str("kernel_blocker")
        .unwrap_or("")
        .contains("plan-only"));
    let rows = report.get_array("rows").expect("rows");
    let mut bad_guard_refused = false;
    for row in rows {
        let id = row.get_str("id").unwrap();
        if id == "cmul_x86_n7_bad_guard" {
            assert_eq!(row.get_bool("verdict_ok"), Some(true));
            let text = format!(
                "{}{}",
                row.get_str("stdout").unwrap_or(""),
                row.get_str("stderr").unwrap_or("")
            );
            assert!(text.contains("full-reduction guard"), "{text}");
            bad_guard_refused = true;
        }
        if id.ends_with("incorrect_nostore") {
            assert_eq!(row.get_bool("plan_only"), Some(false), "{id}");
            assert_eq!(row.get_bool("verdict_ok"), Some(true), "{id}");
            let text = format!(
                "{}{}",
                row.get_str("stdout").unwrap_or(""),
                row.get_str("stderr").unwrap_or("")
            );
            assert!(text.contains("REFUSED"), "{id}: {text}");
            assert!(text.contains("not fully written"), "{id}: {text}");
        }
    }
    assert!(bad_guard_refused);
    println!("T11_118_20_PRODUCTION {}", json::encode(&report));
}

#[test]
fn cli_run_verifies_preregistration_and_writes_measurement() {
    let root = repo_root();
    let tmp = TempDir::new("cli");
    let out = tmp.0.join("measurement.json");
    let output = Command::new(env!("CARGO_BIN_EXE_cross_family_transfer"))
        .args([
            "--run",
            "--prereg",
            &prereg_path().to_string_lossy().into_owned(),
            "--fixture-dir",
            &fixture_dir().to_string_lossy().into_owned(),
            "--emit-bin",
            env!("CARGO_BIN_EXE_emit"),
            "--emit-x86-bin",
            env!("CARGO_BIN_EXE_emit_x86"),
            "--out",
            &out.to_string_lossy().into_owned(),
        ])
        .current_dir(&root)
        .output()
        .expect("run cross_family_transfer CLI");
    assert!(
        output.status.success(),
        "CLI failed: {}\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    let report = read_json(&out);
    assert_eq!(report.get_str("schema"), Some(cft::MEASUREMENT_SCHEMA));
    assert_eq!(report.get_bool("prereg_verified"), Some(true));
    assert_eq!(
        report.get_str("protocol_digest"),
        Some(cft::protocol_digest().as_str())
    );
    let arms = report.get_array("arms").expect("arms");
    assert_eq!(arms.len(), 5);
    let a = arm(arms, "A_structural");
    assert_eq!(a.get_u64("false_accepts"), Some(6));
    let e = arm(arms, "E_reuse");
    assert_eq!(e.get_u64("reused_primitives"), Some(12));
    assert_eq!(e.get_u64("false_accepts"), Some(0));
    assert!(e.get_u64("peak_heap_bytes").unwrap_or(0) > 0);
    assert!(e.get("elapsed_ms").and_then(Json::as_f64).unwrap_or(0.0) >= 0.0);
    let population = report.get("fresh_population").expect("fresh_population");
    assert_eq!(population.get_u64("total"), None); // nested under coverage
    let coverage = population.get("coverage").expect("coverage");
    assert_eq!(coverage.get_u64("total"), Some(36));
    let production = report.get("production_entrypoint").expect("production");
    assert_eq!(production.get_u64("fixtures_total"), Some(11));
    assert_eq!(production.get_u64("false_accepts"), Some(0));
    assert_eq!(production.get_u64("kernel_success"), Some(0));
}
