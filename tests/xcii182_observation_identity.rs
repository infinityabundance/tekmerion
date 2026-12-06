//! XCII.182 / T11.40.1–T11.40.3 — observation identity and exact residuals.
//!
//! These tests pin the three claims the intake makes:
//!
//! * an obligation's identity is derived from its **construction record**, not
//!   from the printed goal, so bound-variable renaming cannot change it;
//! * an `ExactResidual` is compared as coefficient vectors in a shared basis, and
//!   an alignment failure is `Incomparable` with a reason — never a zero vector;
//! * a manifest's completeness is relative to its declared components, and a
//!   missing declared component is a refusal, not a silent omission.

use std::fs;
use std::path::PathBuf;
use std::process::{Command, Output};
use std::time::{SystemTime, UNIX_EPOCH};

use tekmerion::tools::arith_derive::{BasePoly, ExactInt, SemanticContextId};
use tekmerion::tools::residual::{
    ConstructionIdentity, ExactResidual, InductionRule, ObligationId, ObligationPhase,
    ResidualStatus,
};

const PROBLEM: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";
const ATTEMPT: &str = "fedcba9876543210fedcba9876543210fedcba9876543210fedcba9876543210";

const COMPLETENESS_NOTE: &str =
    "completeness is relative to declared components, not proof of exhaustive system dependency closure";

fn scratch(tag: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("clock")
        .as_nanos();
    let dir = std::env::temp_dir().join(format!("tekmerion-xcii182-{tag}-{nanos}"));
    fs::create_dir_all(&dir).expect("create scratch dir");
    dir
}

fn stdout_text(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).to_string()
}

/// Read a JSON string field `"key":"value"` from a single-line record.
fn field<'a>(text: &'a str, key: &str) -> &'a str {
    let marker = format!("\"{key}\":\"");
    let start = text
        .find(&marker)
        .unwrap_or_else(|| panic!("missing field {key:?} in {text}"))
        + marker.len();
    let rest = &text[start..];
    let end = rest.find('"').expect("a closing quote");
    &rest[..end]
}

// --- 1. Alpha-renaming invariance of the construction identity ----------------

#[test]
fn the_construction_identity_does_not_depend_on_bound_variable_names() {
    // The construction record carries region, rule, invariant component and
    // transition — never the binder.  Two goals differing only by `j` vs `k`
    // are built from the same construction record, so their identities match.
    let over_j = ConstructionIdentity::new(
        "region=0x1400..0x1440@0x1408",
        InductionRule::Preservation,
        "invariant=highdigits",
        "transition=0x1410:add",
    );
    let over_k = ConstructionIdentity::new(
        "region=0x1400..0x1440@0x1408",
        InductionRule::Preservation,
        "invariant=highdigits",
        "transition=0x1410:add",
    );
    assert_eq!(
        ObligationId::from_construction(&over_j),
        ObligationId::from_construction(&over_k)
    );
    assert_eq!(
        SemanticContextId::of_construction(&over_k).as_str(),
        SemanticContextId::of_construction(&over_j).as_str()
    );
    // The identity is a stable digest, not a printed goal.
    let id = ObligationId::from_construction(&over_j);
    assert_eq!(id.phase, ObligationPhase::Back);
    assert_eq!(id.identity.len(), 64);
    assert!(id.identity.chars().all(|c| c.is_ascii_hexdigit()));
    // Sensitivity: different constructed data must change the identity.
    let mut other = over_j.clone();
    other.transition = "transition=0x1414:sub".to_string();
    assert_ne!(
        ObligationId::from_construction(&over_j),
        ObligationId::from_construction(&other)
    );
}

// --- 4. The exact residual worked example ------------------------------------

fn base_poly() -> BasePoly {
    // `B = 2^64`, exactly.
    BasePoly::from_exact_coeffs(vec![ExactInt::from_u128(1u128 << 64)])
}

fn constant(value: i64) -> BasePoly {
    BasePoly::constant(value)
}

fn basis() -> Vec<String> {
    vec!["x".to_string(), "y".to_string(), "z".to_string()]
}

#[test]
fn exact_residual_worked_example() {
    let basis = basis();
    let r0 = ExactResidual::in_basis(
        &basis,
        &[
            ("x".to_string(), base_poly()),
            ("y".to_string(), constant(1)),
            ("z".to_string(), constant(-1)),
        ],
    );
    let r1 = ExactResidual::in_basis(
        &basis,
        &[
            ("y".to_string(), constant(1)),
            ("z".to_string(), constant(-1)),
        ],
    );
    let r2 = ExactResidual::in_basis(&basis, &[]);

    assert_eq!(r0.status, ResidualStatus::Comparable);
    assert_eq!(
        r0.coefficients,
        vec![base_poly(), constant(1), constant(-1)]
    );
    assert_eq!(
        r1.coefficients,
        vec![BasePoly::zero(), constant(1), constant(-1)]
    );
    assert_eq!(
        r2.coefficients,
        vec![BasePoly::zero(), BasePoly::zero(), BasePoly::zero()]
    );

    let sequence =
        ExactResidual::sequence_differences(&[r0, r1, r2]).expect("the sequence is comparable");
    assert_eq!(sequence.d.len(), 2);
    assert_eq!(sequence.s.len(), 1);
    // d1 = r1 - r0 = (-B, 0, 0)
    assert_eq!(
        sequence.d[0].coefficients,
        vec![base_poly().neg(), BasePoly::zero(), BasePoly::zero()]
    );
    // d2 = r2 - r1 = (0, -1, 1)
    assert_eq!(
        sequence.d[1].coefficients,
        vec![BasePoly::zero(), constant(-1), constant(1)]
    );
    // s2 = d2 - d1 = (B, -1, 1)
    assert_eq!(
        sequence.s[0].coefficients,
        vec![base_poly(), constant(-1), constant(1)]
    );

    // Compare the components with exact integers, not text.
    let big = ExactInt::from_u128(1u128 << 64);
    assert_eq!(
        sequence.d[0].coefficients[0].as_constant(),
        Some(big.clone().neg())
    );
    assert_eq!(sequence.s[0].coefficients[0].as_constant(), Some(big));
    assert_eq!(
        sequence.s[0].coefficients[1].as_constant(),
        Some(ExactInt::from_i64(-1))
    );
    assert_eq!(
        sequence.s[0].coefficients[2].as_constant(),
        Some(ExactInt::from_i64(1))
    );
}

// --- 5. Basis mismatch is incomparable, never zero ---------------------------

#[test]
fn a_basis_mismatch_is_incomparable_never_zero() {
    let basis = basis();
    let other_basis = vec!["x".to_string(), "w".to_string()];
    let left = ExactResidual::in_basis(&basis, &[("y".to_string(), constant(1))]);
    let right = ExactResidual::in_basis(&other_basis, &[("w".to_string(), constant(1))]);
    assert!(left.is_comparable());
    assert!(right.is_comparable());
    assert!(
        left.difference(&right).is_none(),
        "different bases must not be subtracted"
    );
    assert!(
        left.sum(&right).is_none(),
        "different bases must not be added"
    );

    // A term outside the declared basis is incomparable with the reason, and no
    // zero vector is fabricated.
    let outside = ExactResidual::in_basis(&basis, &[("q".to_string(), constant(1))]);
    match &outside.status {
        ResidualStatus::Incomparable(reason) => {
            assert!(reason.contains("outside the declared basis"), "{reason}");
        }
        ResidualStatus::Comparable => panic!("a term outside the basis must be incomparable"),
    }
    assert!(
        outside.coefficients.is_empty(),
        "an incomparable residual carries no fabricated coefficient vector"
    );
}

// --- 6. Manifest completeness relative to declared components ----------------

#[test]
fn a_missing_declared_manifest_component_is_a_refusal_and_closure_is_relative() {
    let dir = scratch("manifest");

    // Complete: the one declared component exists.
    let present = dir.join("present.txt");
    fs::write(&present, "declared").expect("write present component");
    let complete_output = dir.join("complete.manifest");
    let complete = Command::new(env!("CARGO_BIN_EXE_capture_outcome"))
        .arg("manifest")
        .arg("--kind")
        .arg("kernel")
        .arg("--output")
        .arg(&complete_output)
        .arg("--hash")
        .arg(&present)
        .output()
        .expect("run manifest");
    assert!(
        complete.status.success(),
        "a fully hashed manifest must succeed: {complete:?}"
    );
    let complete_text = fs::read_to_string(&complete_output).expect("read complete manifest");
    assert!(
        complete_text.contains("closure=complete"),
        "{complete_text}"
    );
    assert!(complete_text.contains(COMPLETENESS_NOTE), "{complete_text}");
    assert!(
        stdout_text(&complete).contains(COMPLETENESS_NOTE),
        "the CLI must publish the scoping sentence"
    );

    // Missing: a declared component that cannot be read is a refusal (exit 5),
    // recorded explicitly, never silently omitted.
    let missing = dir.join("absent.txt");
    let open_output = dir.join("open.manifest");
    let open = Command::new(env!("CARGO_BIN_EXE_capture_outcome"))
        .arg("manifest")
        .arg("--kind")
        .arg("kernel")
        .arg("--output")
        .arg(&open_output)
        .arg("--hash")
        .arg(&missing)
        .output()
        .expect("run manifest");
    assert!(!open.status.success(), "a missing component must refuse");
    assert_eq!(open.status.code(), Some(5), "refusal exit status");
    let open_text = fs::read_to_string(&open_output).expect("read open manifest");
    assert!(open_text.contains("closure=open"), "{open_text}");
    assert!(
        open_text.contains(&format!("missing={}", missing.display())),
        "{open_text}"
    );
    assert!(open_text.contains(COMPLETENESS_NOTE), "{open_text}");

    let _ = fs::remove_dir_all(&dir);
}

// --- 7. The observation CLI mints all four roles, no `--role` ----------------

#[test]
fn the_observation_cli_mints_all_four_roles_without_a_role_argument() {
    let dir = scratch("observation");
    let snapshot = dir.join("snapshot.txt");
    fs::write(&snapshot, "`goal`").expect("write snapshot");

    let mut roles = std::collections::BTreeSet::new();
    let mut phases = std::collections::BTreeSet::new();
    let mut identities = std::collections::BTreeSet::new();
    let mut contexts = std::collections::BTreeSet::new();

    for induction in ["initialisation", "preservation", "exit", "zero-trip"] {
        let output = Command::new(env!("CARGO_BIN_EXE_capture_outcome"))
            .arg("observation")
            .arg("--problem")
            .arg(PROBLEM)
            .arg("--attempt")
            .arg(ATTEMPT)
            .arg("--region")
            .arg("region=0x1000..0x1040@0x1008")
            .arg("--induction")
            .arg(induction)
            .arg("--invariant")
            .arg("invariant=acc(read X6 s)")
            .arg("--transition")
            .arg("transition=0x1010:add")
            .arg("--subgoals")
            .arg("1")
            .arg("--snapshot")
            .arg(&snapshot)
            .output()
            .expect("run observation");
        assert!(output.status.success(), "{induction} failed: {output:?}");
        let stdout = stdout_text(&output);
        roles.insert(field(&stdout, "role").to_string());
        phases.insert(field(&stdout, "phase").to_string());
        identities.insert(field(&stdout, "identity").to_string());
        contexts.insert(field(&stdout, "context").to_string());
    }

    assert_eq!(roles.len(), 4, "all four roles must be mintable");
    assert_eq!(identities.len(), 4, "each role has its own obligation id");
    assert_eq!(contexts.len(), 4, "each role has its own semantic context");
    assert_eq!(phases.len(), 4, "each rule maps to its own phase");

    // The caller can no longer assert the role.
    let rejected = Command::new(env!("CARGO_BIN_EXE_capture_outcome"))
        .arg("observation")
        .arg("--problem")
        .arg(PROBLEM)
        .arg("--attempt")
        .arg(ATTEMPT)
        .arg("--role")
        .arg("entry")
        .arg("--subgoals")
        .arg("1")
        .arg("--snapshot")
        .arg(&snapshot)
        .output()
        .expect("run observation");
    assert!(!rejected.status.success(), "--role must be rejected");
    assert!(
        String::from_utf8_lossy(&rejected.stderr).contains("unknown argument"),
        "stderr={}",
        String::from_utf8_lossy(&rejected.stderr)
    );

    let _ = fs::remove_dir_all(&dir);
}
