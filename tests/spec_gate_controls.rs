//! T11.69.6 — offline controls for the `addMulVVW` specification gate.
//!
//! The gate is a self-contained OCaml script loaded into the stamped HOL Light
//! image.  It is driven through `tools/run_go_addmulvvw_concrete_gate.sh`, which
//! compiles, links and runs it under `tools/cap.sh 12G` (the wrapper caps a
//! single process; one gate run is all this test asks for).  The run is
//! hermetic: no network, no proofs, and the statement fixtures are read-only.
//!
//! What is asserted on a single `--selfcheck r2 r3` run:
//!
//! * r2 (the bare universal conjunction) is `REFUTED` with exit 1;
//! * r3 (the superseded implication form) is `WITNESSED` with exit 0;
//! * the whole-statement table is r2 18/6/0 and r3 18/0/6 (checked by the gate
//!   and reproduced in `research/receipts/xcii412-gate-domain.md`);
//! * the concrete-only path is capped at L2, and no verdict ever prints L4/L5;
//! * mutant M16 (`P_ADX = (b = 1)`, `P_generic = (b <> 1 /\ b <> 42)`) is
//!   refused by the 256-value dispatch domain, naming `b = 42`, while the old
//!   four-value sample accepts it.
//!
//! The fixtures are asserted to exist *before* the stamp check, so deleting
//! either statement fails this test even on a host without the stamped image.
//! When the stamped HOL directory (`.bench/hol-light-stamp3`, or `$HOL_LIGHT_DIR`)
//! is absent the executable half is skipped with a printed reason rather than
//! failing: the image is git-ignored and cannot be assumed in every checkout.
//! On this host the run takes about ten seconds, well under the two-minute
//! budget.  The executable controls are also available by hand:
//!
//! ```text
//! tools/run_go_addmulvvw_concrete_gate.sh --selfcheck \
//!     research/specs/go-addmulvvw-statement-r2.txt \
//!     research/specs/go-addmulvvw-statement-r3.txt
//! ```
//!
//! and, for the isolated before/after demonstration:
//!
//! ```text
//! tools/run_go_addmulvvw_concrete_gate.sh --selftest-partition-old \
//!     research/specs/go-addmulvvw-statement-r3.txt
//! ```

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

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

/// The stamped HOL Light directory, if one is present.  `$HOL_LIGHT_DIR` wins;
/// otherwise the repository's `.bench` stamp is used.  A usable stamp has the
/// OCaml compiler the run script invokes.
fn hol_stamp() -> Option<PathBuf> {
    let candidates = [
        std::env::var_os("HOL_LIGHT_DIR").map(PathBuf::from),
        Some(repo().join(".bench/hol-light-stamp3")),
    ];
    candidates
        .into_iter()
        .flatten()
        .find(|p| Path::new(p).join("_opam/bin/ocamlc").is_file())
}

fn assert_fixture(path: &Path) {
    assert!(
        path.is_file(),
        "statement fixture is missing: {} (T11.69.6 requires it)",
        path.display()
    );
}

/// The cap to pass to the inner gate driver.  `tools/cap.sh` sets both the soft
/// and the hard `RLIMIT_AS`, so an outer `cap.sh 8G -- cargo test` leaves the
/// inner 12G default unraisable.  Read the inherited hard limit and use it when
/// it is finite; otherwise use the driver's 12G default.
fn cap_mem() -> String {
    if let Ok(out) = Command::new("bash").arg("-c").arg("ulimit -Hv").output() {
        if out.status.success() {
            let text = String::from_utf8_lossy(&out.stdout);
            if let Ok(kb) = text.trim().parse::<u64>() {
                let capped_kb = kb.min(12 * 1024 * 1024);
                let g = capped_kb / (1024 * 1024);
                if g > 0 {
                    return format!("{g}G");
                }
            }
        }
    }
    "12G".to_string()
}

/// One gate run drives every T11.69 control.  The fixtures are checked first so
/// a deleted statement fails here regardless of whether the HOL image exists.
#[test]
fn spec_gate_refutes_r2_witnesses_r3_and_refuses_m16() {
    let root = repo();
    let r2 = root.join("research/specs/go-addmulvvw-statement-r2.txt");
    let r3 = root.join("research/specs/go-addmulvvw-statement-r3.txt");
    assert_fixture(&r2);
    assert_fixture(&r3);

    let Some(stamp) = hol_stamp() else {
        eprintln!(
            "spec_gate_controls: no stamped HOL Light image found \
             (set HOL_LIGHT_DIR); skipping the executable gate run. \
             Fixtures were still verified present."
        );
        return;
    };

    let script = root.join("tools/run_go_addmulvvw_concrete_gate.sh");
    assert!(
        script.is_file(),
        "gate driver is missing: {}",
        script.display()
    );

    // The run script caps its compile/link/run internally; feed it the
    // inherited limit so a nested `cap.sh 8G` outer cap is not exceeded.
    let work = std::env::temp_dir().join(format!("tekmerion-spec-gate-{}", std::process::id()));
    let capmem = cap_mem();
    let out = Command::new(&script)
        .arg("--selfcheck")
        .arg(&r2)
        .arg(&r3)
        .current_dir(&root)
        .env("HOL_LIGHT_DIR", &stamp)
        .env("WORKDIR", &work)
        .env("CAPMEM", &capmem)
        .output()
        .unwrap_or_else(|e| panic!("running {}: {e}", script.display()));
    let text = combined(&out);

    assert!(
        out.status.success(),
        "the gate self-check did not succeed (status {:?}):\n{text}",
        out.status.code()
    );

    // (a) r2 is REFUTED with exit 1.
    assert!(
        text.contains("SELFCHECK r2 = REFUTED (exit 1)"),
        "r2 was not REFUTED with exit 1:\n{text}"
    );
    // (b) r3 is WITNESSED with exit 0.
    assert!(
        text.contains("SELFCHECK r3 = WITNESSED (exit 0)"),
        "r3 was not WITNESSED with exit 0:\n{text}"
    );
    // (c) The concrete-only path is capped at L2, and L4/L5 never print.
    assert!(
        text.contains("SELFCHECK concrete-only(r3) assurance=L2"),
        "the concrete-only evaluation did not report L2:\n{text}"
    );
    assert!(
        !text.contains("assurance=L4") && !text.contains("assurance=L5"),
        "a verdict printed L4/L5, which this gate must never reach:\n{text}"
    );
    // (d) The whole-statement tables are the frozen 18/6/0 and 18/0/6.
    assert!(
        text.contains("witness_satisfies=18 concrete_refutes=6 input_inadmissible=0"),
        "the r2 whole-statement table changed:\n{text}"
    );
    assert!(
        text.contains("witness_satisfies=18 concrete_refutes=0 input_inadmissible=6"),
        "the r3 whole-statement table changed:\n{text}"
    );
    // (e) M16 (b = 1 / b <> 1 /\ b <> 42) is refused at b = 42.
    assert!(
        text.contains("PARTITION_M16_OLD = ACCEPT"),
        "the old four-value sample no longer accepts M16 (the escape is gone):\n{text}"
    );
    assert!(
        text.contains("SELFCHECK M16 = REFUSED"),
        "M16 was not refused by the 256-value domain:\n{text}"
    );
    assert!(
        text.contains("b = 42"),
        "the refusal did not name the uncovered byte b = 42:\n{text}"
    );

    let _ = fs::remove_dir_all(&work);
}

/// Cheap source-contract guard (no HOL image needed).  It fails if the
/// exhaustive-domain walk, the M16 mutant, or the L3 assurance cap is removed.
#[test]
fn spec_gate_source_keeps_the_full_domain_and_the_assurance_cap() {
    let gate = fs::read_to_string(repo().join("tools/go_addmulvvw_concrete_gate.ml"))
        .expect("the specification gate source must be readable");

    // The freeze path enumerates the actual 256-value byte domain.
    assert!(
        gate.contains("List.init 256 (fun i -> i)"),
        "the gate must enumerate all 256 dispatch-byte values"
    );
    assert!(
        gate.contains("path_partition_check_with all_byte_values cons_text"),
        "the freeze partition check must use the full byte domain"
    );
    // M16 is a permanent mutant, and the uncovered byte is named.
    assert!(gate.contains("m16_nonexhaustive"), "M16 must be defined");
    assert!(
        gate.contains("word 42:byte"),
        "M16 must exclude b = 42 in the generic guard"
    );
    assert!(
        gate.contains("not exhaustive: no path applies at b = %d"),
        "the partition refusal must name the uncovered byte"
    );
    // The assurance level is derived, capped at L3; L4/L5 are unreachable.
    assert!(
        gate.contains("let assurance_of ~structured ~arith_decided ~machine_nonvacuous"),
        "the assurance level must be derived from what was evaluated"
    );
    assert!(
        gate.contains(
            "if n >= 3 then \"L3\" else if n = 2 then \"L2\" else if n = 1 then \"L1\" else \"L0\""
        ),
        "assurance_name must map anything at or above L3 back to L3"
    );
    assert!(
        !gate.contains("\"L4\"") && !gate.contains("\"L5\""),
        "the gate must not be able to print L4 or L5"
    );
}
