//! T11.64.11 — known-wrong inputs for the evidence checkers, and inventory rot.
//!
//! Two jobs:
//!
//! * `evidence_admission_refuses_a_substituted_certificate` — the strict
//!   admission in `tools/evidence_dimensions.py --admit-strict` is fed a real
//!   bound observation with its `certificate.sha256` substituted. Admission must
//!   refuse it (`refused 1`, `certificate:sha256-mismatch`) and exit non-zero.
//! * `checkers_inventory_references_exist` — `research/CHECKERS.md` names a test
//!   for each controlled checker. Every `path::test` reference in that table must
//!   still resolve to a `fn` in the named file, so a renamed or deleted control
//!   breaks `cargo test` instead of leaving a stale row.

use std::fs;
use std::path::PathBuf;
use std::process::{Command, Output};

use tekmerion::tools::arith_derive::{
    certify_machine_transition, falsify_small_radix, BasePoly, CombinedPass, EntryCancellation,
    InversePrecondition, LinearEquation, MachineCertification, MachineCertificationRefusal,
    Quantity,
};

fn repo() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn combined(out: &Output) -> String {
    format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    )
}

fn scratch(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "tekmerion-checker-controls-{}-{tag}",
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap_or_else(|e| panic!("{}: {e}", dir.display()));
    dir
}

#[test]
fn evidence_admission_refuses_a_substituted_certificate() {
    let root = repo();
    let fixture = root.join(
        "research/axis-a/observations/x86__bignum_add_p256__BIGNUM_ADD_P256_CORRECT/observation.json",
    );
    assert!(
        fixture.is_file(),
        "the bound-observation fixture is missing: {}",
        fixture.display()
    );

    let dir = scratch("substituted-certificate");
    let case = dir.join("case");
    fs::create_dir_all(&case).unwrap();
    let dest = case.join("observation.json");

    // Copy the observation and replace the recorded certificate digest. The
    // actual certificate bytes are unchanged, so strict admission must notice
    // that the recorded digest no longer names them.
    let mutate = "import json,sys\n\
         d=json.load(open(sys.argv[1],encoding='utf-8'))\n\
         d['certificate']['sha256']='0'*64\n\
         json.dump(d,open(sys.argv[2],'w',encoding='utf-8'))\n";
    let wrote = Command::new("python3")
        .arg("-c")
        .arg(mutate)
        .arg(&fixture)
        .arg(&dest)
        .output()
        .unwrap_or_else(|e| panic!("running python3 to mutate the fixture: {e}"));
    assert!(
        wrote.status.success(),
        "mutation helper failed:\n{}",
        combined(&wrote)
    );

    let out = Command::new("python3")
        .arg(root.join("tools/evidence_dimensions.py"))
        .arg("--admit-strict")
        .arg(&dir)
        .current_dir(&root)
        .output()
        .unwrap_or_else(|e| panic!("running evidence_dimensions.py --admit-strict: {e}"));
    let text = combined(&out);
    assert!(
        !out.status.success(),
        "a substituted certificate was admitted:\n{text}"
    );
    assert!(
        text.contains("refused 1"),
        "admission did not report a refusal:\n{text}"
    );
    assert!(
        text.contains("certificate:sha256-mismatch"),
        "admission did not name the substituted certificate:\n{text}"
    );
}

/// T11.65.14 layer claim: the universal machine-transition verdict cannot be
/// satisfied from the small-radix grid.  A pass that clears the grid and the
/// symbolic transport still returns `Unavailable` without a kernel witness.
#[test]
fn certify_machine_transition_without_a_kernel_witness_is_unavailable() {
    let pre = InversePrecondition::admit(Quantity::value("n0"), Quantity::value("w"));
    let cancellation = EntryCancellation::derive(
        &pre,
        Quantity::value("z0"),
        Quantity::value("q"),
        Quantity::value("u"),
        Quantity::value("low"),
        Quantity::value("high"),
        Quantity::value("t"),
    );
    // The corrected entry carry is exactly the contribution the grid accepts.
    let mut contribution = LinearEquation::zero();
    contribution.add_term(cancellation.entry_carry.clone(), BasePoly::constant(1));
    let pass = CombinedPass::build(
        Quantity::value("T_next"),
        Quantity::value("T"),
        contribution,
    );

    // The search clears its tested domain ...
    assert_eq!(
        falsify_small_radix(&pass, &pre, &cancellation),
        Ok(None),
        "the corrected entry carry must clear the small-radix grid"
    );

    // ... and that is still not a certificate: the universal layer refuses to
    // be satisfied from the grid.
    assert_eq!(
        certify_machine_transition(&pass, &pre, &cancellation, None),
        MachineCertification::Unavailable(MachineCertificationRefusal::MissingKernelTheorem),
        "the grid cannot substitute for a kernel theorem"
    );
}

/// T11.65.14 layer claim: the specification gate's state keying (`s'`→`s`) is
/// exercised.  Running the HOL gate is not cheap in `cargo test`, so this is a
/// source-contract guard: it fails if the refusal, its wiring, the M7 mutation,
/// or the gate's own runtime expectation is removed.  The executable control is
/// `tools/run_go_addmulvvw_concrete_gate.sh --selftest-interpretation` (recorded
/// in `research/receipts/xcii385-spec-gate-interpretation.md`).
#[test]
fn spec_gate_state_keying_refuses_the_pre_state_argument() {
    let gate = fs::read_to_string(repo().join("tools/go_addmulvvw_concrete_gate.ml"))
        .expect("the specification gate source must be readable");

    // The refusal compares the atom's state with the postcondition's own bound
    // variable and names both states.
    assert!(gate.contains("let require_post_state env what st"));
    assert!(gate.contains("aconv st env.post_state"));
    assert!(gate.contains("state argument %s is not the post-state variable %s"));

    // Every state atom is routed through it.
    for atom in ["atom_bignum", "atom_val", "atom_read_reg"] {
        assert!(
            gate.contains(&format!("require_post_state env \"{atom}\" st")),
            "{atom} must key its state argument"
        );
    }

    // M7 swaps the conclusion's post-state `s'` for the pre-state `s`, and the
    // interpretation self-test requires the keyed run to refuse it while the
    // state-blind run accepts it.
    assert!(gate.contains("bignum_from_memory (z,16) s' +"));
    assert!(gate.contains("bignum_from_memory (z,16) s +"));
    assert!(gate.contains("let ok_m7 ="));
    assert!(gate.contains("all_have v_unsupported m7_after"));
    assert!(gate.contains("detail_contains \"atom_bignum: state argument\" m7_after"));
}

/// Every `path::test` reference in `research/CHECKERS.md` still exists.
#[test]
fn checkers_inventory_references_exist() {
    let root = repo();
    let inventory = root.join("research/CHECKERS.md");
    let text = fs::read_to_string(&inventory)
        .unwrap_or_else(|e| panic!("reading {}: {e}", inventory.display()));

    let mut checked = 0usize;
    for token in
        text.split(|c: char| c.is_whitespace() || matches!(c, '`' | '|' | '(' | ')' | ',' | ';'))
    {
        let Some((file, test)) = token.split_once("::") else {
            continue;
        };
        if !file.ends_with(".rs") || !(file.starts_with("tests/") || file.starts_with("src/")) {
            continue;
        }
        let path = root.join(file);
        assert!(
            path.is_file(),
            "CHECKERS.md cites a missing file: {file} (for {token})"
        );
        let body =
            fs::read_to_string(&path).unwrap_or_else(|e| panic!("reading {}: {e}", path.display()));
        assert!(
            body.contains(&format!("fn {test}")),
            "CHECKERS.md cites a missing test: {file}::{test}"
        );
        checked += 1;
    }
    assert!(
        checked >= 15,
        "the inventory should cite at least 15 controls, found {checked}"
    );
}
