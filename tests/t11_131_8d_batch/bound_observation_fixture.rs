//! Ported `tests/bound_observation_fixture.py` (T11.131.8d).
//!
//! The fixture builder itself is native (`crate::support::build_bound_fixture`,
//! using the ported evidence/adjudication libraries). These tests exercise its
//! six behaviours: arm and x86 builds, observations-root layout, canonical
//! recomputation/keys, unsupported arch refusal and missing statement-digest
//! refusal. No Python runtime and no real proof tree is read.

use std::fs;
use std::panic::{catch_unwind, AssertUnwindSafe};

use tekmerion::tools::evidence_bound as bound;
use tekmerion::tools::evidence_util as eu;
use tekmerion::tools::sha256;

use crate::support::*;

const ARM_TASK: &str = "arm.bignum_add.BIGNUM_ADD_CORRECT";
const X86_TASK: &str = "x86.bignum_triple_p521.BIGNUM_TRIPLE_P521_CORRECT";

#[test]
fn arm_fixture_builds_a_recomputable_record_at_default_path() {
    let tmp = TempDir::new("boff-arm");
    let root = tmp.path().join("fixture");
    let fixture = build_bound_fixture(&repo_root(), &root, ARM_TASK, None, None);
    assert_eq!(fixture.record_path, root.join("observation.json"));
    assert!(fixture.record_path.is_file());
    assert_eq!(
        fixture.record.get_str("schema"),
        Some(bound::BOUND_OBSERVATION_SCHEMA)
    );
    assert_eq!(fixture.record.get_str("task"), Some(ARM_TASK));
    assert_eq!(fixture.record.get_str("arch"), Some("arm"));
    assert_eq!(fixture.record.get_str("exposure"), Some("clean-object"));
    let artifact = fixture.record.get("artifact").unwrap();
    assert_eq!(
        artifact.get_str("sha256"),
        Some(sha256_file(&fixture.artifact_path).as_str())
    );
}

#[test]
fn x86_fixture_and_observations_root_layout() {
    let tmp = TempDir::new("boff-x86");
    let root = tmp.path().join("fixture");
    let obs = tmp.path().join("observations");
    let fixture = build_bound_fixture(&repo_root(), &root, X86_TASK, None, Some(&obs));
    let expected = obs
        .join(X86_TASK.replace('.', "__"))
        .join("observation.json");
    assert_eq!(fixture.record_path, expected);
    assert!(fixture.record_path.is_file());
    assert_eq!(fixture.record.get_str("arch"), Some("x86"));
    assert_eq!(fixture.record.get_str("task"), Some(X86_TASK));
}

#[test]
fn record_recomputes_with_keys_and_matches_library() {
    let tmp = TempDir::new("boff-recompute");
    let root = tmp.path().join("fixture");
    let fixture = build_bound_fixture(&repo_root(), &root, ARM_TASK, None, None);
    for key in ["K_proof", "K_construction", "K_observation"] {
        let value = fixture.record.get("keys").unwrap().get(key).unwrap();
        assert!(value.as_str().is_some(), "missing key {key}");
    }
    let ctx = eu::EvidenceContext::new(repo_root());
    let result = bound::recompute_bound_observation(&ctx, &fixture.record, true, None);
    assert!(result.problems.is_empty(), "{:?}", result.problems);
    let on_disk = parse_json_file(&fixture.record_path);
    assert_eq!(on_disk.get_str("task"), Some(ARM_TASK));
    assert_eq!(
        on_disk
            .get("dependencies")
            .and_then(|d| d.get_str("sha256"))
            .map(str::to_string),
        fixture
            .record
            .get("dependencies")
            .and_then(|d| d.get_str("sha256"))
            .map(str::to_string)
    );
}

#[test]
fn fixture_build_is_deterministic_at_same_root() {
    let tmp = TempDir::new("boff-deterministic");
    let root = tmp.path().join("fixture");
    let first = build_bound_fixture(&repo_root(), &root, ARM_TASK, None, None);
    let first_bytes = fs::read(&first.record_path).unwrap();
    let second = build_bound_fixture(&repo_root(), &root, ARM_TASK, None, None);
    let second_bytes = fs::read(&second.record_path).unwrap();
    assert_eq!(first_bytes, second_bytes);
    assert_eq!(first.record, second.record);
}

#[test]
fn unsupported_arch_is_refused() {
    let tmp = TempDir::new("boff-arch");
    let root = tmp.path().join("fixture");
    let result = catch_unwind(AssertUnwindSafe(|| {
        build_bound_fixture(
            &repo_root(),
            &root,
            "mips.bignum_add.BIGNUM_ADD_CORRECT",
            None,
            None,
        )
    }));
    assert!(result.is_err(), "unsupported arch must be refused");
}

#[test]
fn missing_expected_statement_digest_is_refused() {
    let tmp = TempDir::new("boff-statement");
    let root = tmp.path().join("fixture");
    let result = catch_unwind(AssertUnwindSafe(|| {
        build_bound_fixture(
            &repo_root(),
            &root,
            "arm.no_such_task.NO_SUCH_THEOREM_CORRECT",
            None,
            None,
        )
    }));
    assert!(
        result.is_err(),
        "missing expected statement digest must be refused"
    );
}

#[test]
fn artifact_override_and_identity_documents_are_bound() {
    let tmp = TempDir::new("boff-artifact");
    let root = tmp.path().join("fixture");
    let bytes = b"t11-131-8d-custom-artifact";
    let fixture = build_bound_fixture(&repo_root(), &root, ARM_TASK, Some(bytes), None);
    assert_eq!(fs::read(&fixture.artifact_path).unwrap(), bytes);
    let art = fixture.record.get("artifact").unwrap();
    assert_eq!(art.get_i64("bytes"), Some(bytes.len() as i64));
    assert_eq!(art.get_str("sha256"), Some(sha256::hex(bytes).as_str()));
    assert!(fixture
        .record
        .get("engine")
        .and_then(|e| e.get_str("identity_sha256"))
        .is_some());
    assert!(fixture
        .record
        .get("kernel")
        .and_then(|k| k.get_str("identity_sha256"))
        .is_some());
}
