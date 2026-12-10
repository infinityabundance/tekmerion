//! T11.69.6 / T11.70 — offline controls for the `addMulVVW` specification gate.
//!
//! The gate is a self-contained OCaml script loaded into the stamped HOL Light
//! image.  It is driven through `tools/run_go_addmulvvw_concrete_gate.sh`, which
//! compiles, links and runs it under `tools/cap.sh 12G` (the wrapper caps a
//! single process; one gate run is all a test asks for).  The run is hermetic:
//! no network, no proofs, and the statement fixtures are read-only.  The runner
//! injects `research/specs/go-addmulvvw-dispatch.tsv` as the decoded dispatch
//! fact (obligation ii).
//!
//! `--selfcheck` asserts, on one run:
//!
//! * r2 (the bare universal conjunction) is `REFUTED` with exit 1;
//! * r3 (the implication form) is `WITNESSED` with exit 0;
//! * the whole-statement tables are r2 18/6/0 and r3 18/0/6;
//! * the concrete-only path is capped at L2;
//! * the structural path reaches L4 only through the kernel partition theorem
//!   (hyps=0, mask [1;2;3]) plus the decoded dispatch fact; L5 never prints;
//! * M16 (`P_ADX = (b = 1)`, `P_generic = (b <> 1 /\ b <> 42)`) is refused by
//!   the 256-value dispatch domain, naming `b = 42`.
//!
//! `--selftest-escapes` (T11.70) asserts the three source-inspection escapes
//! are closed:
//!
//! * the partition theorem is proved and its digest is printed;
//! * obligation (ii) is refused when the dispatch fact is absent or names a
//!   different byte;
//! * a look-alike dispatch atom with a different state operand is refused by
//!   name (M18);
//! * `word 257` is read as `word 1` at 8 bits: the old reading grows an overlap
//!   at `b = 1`, the truncated reading is equivalent to the baseline (M17),
//!   backed by `257 MOD 256 = 1`;
//! * the kernel theorem itself refuses M16;
//! * L5 maps to L4, i.e. it is unreachable.
//!
//! The fixtures are asserted to exist *before* the stamp check, so deleting
//! either statement fails this test even on a host without the stamped image.
//!
//! The stamped HOL directory (`.bench/hol-light-stamp3`, or `$HOL_LIGHT_DIR`)
//! decides whether the executable half can run.  There are two modes, selected
//! by `TEKMERION_SPEC_GATE_STRICT`:
//!
//! * **lenient** (default, developer checkout, `0`/`false`/`lenient`): an
//!   absent image prints an explicit `SKIP (lenient)` reason and the executable
//!   half is skipped;
//! * **strict** (assurance CI, release qualification, sealed experiments,
//!   `1`/`true`/`strict`): an absent image is a hard failure.  A control that
//!   can skip is not a control, so a CI runner that loses the image must fail.
//!
//! An unrecognised value is refused rather than guessed at.  `$HOL_LIGHT_DIR`,
//! when set, is authoritative: a wrong explicit path is not silently replaced
//! by `.bench`.  The sealed/release path must call:
//!
//! ```text
//! TEKMERION_SPEC_GATE_STRICT=1 tools/cap.sh 12G -- \
//!     cargo test --offline --test spec_gate_controls -- --test-threads=1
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

/// The mode switch.  Unset defaults to lenient; an unrecognised value is an
/// error, so a typo cannot silently downgrade a strict run to a skip.
const MODE_ENV: &str = "TEKMERION_SPEC_GATE_STRICT";

fn parse_mode(raw: Option<&str>) -> Result<bool, String> {
    match raw {
        None => Ok(false),
        Some(value) => match value.trim().to_ascii_lowercase().as_str() {
            "" | "0" | "false" | "lenient" => Ok(false),
            "1" | "true" | "strict" => Ok(true),
            other => Err(format!(
                "{MODE_ENV}={other:?} is not one of 1/true/strict or 0/false/lenient"
            )),
        },
    }
}

fn strict_mode() -> bool {
    match std::env::var(MODE_ENV) {
        Ok(value) => parse_mode(Some(&value)).unwrap_or_else(|e| panic!("spec_gate_controls: {e}")),
        Err(std::env::VarError::NotPresent) => parse_mode(None).unwrap_or(false),
        Err(e) => panic!("spec_gate_controls: cannot read {MODE_ENV}: {e}"),
    }
}

/// The stamped HOL Light directory, if one is present.  A usable stamp has the
/// OCaml compiler the run script invokes.  `$HOL_LIGHT_DIR` is authoritative
/// when set: a wrong explicit path is a missing image, never a reason to fall
/// back to `.bench` behind the caller's back.
fn hol_stamp() -> Option<PathBuf> {
    if let Some(explicit) = std::env::var_os("HOL_LIGHT_DIR").map(PathBuf::from) {
        return explicit
            .join("_opam/bin/ocamlc")
            .is_file()
            .then_some(explicit);
    }
    let fallback = repo().join(".bench/hol-light-stamp3");
    fallback
        .join("_opam/bin/ocamlc")
        .is_file()
        .then_some(fallback)
}

/// Pure form of the stamp decision, so both modes are testable without a real
/// image (or a real absence).
fn stamp_or_skip_decision(strict: bool, stamp: Option<PathBuf>) -> Option<PathBuf> {
    match stamp {
        Some(stamp) => Some(stamp),
        None if strict => panic!(
            "spec_gate_controls: FAIL (strict): no stamped HOL Light image found \
             (HOL_LIGHT_DIR is unset or not a usable stamp; .bench/hol-light-stamp3 \
             is absent). A control that can skip is not a control: set \
             TEKMERION_SPEC_GATE_STRICT=0 only for a developer checkout."
        ),
        None => {
            eprintln!(
                "spec_gate_controls: SKIP (lenient): no stamped HOL Light image found \
                 (set HOL_LIGHT_DIR or build .bench/hol-light-stamp3); fixtures were \
                 still verified present. Strict runs set TEKMERION_SPEC_GATE_STRICT=1."
            );
            None
        }
    }
}

fn stamp_or_skip(strict: bool) -> Option<PathBuf> {
    stamp_or_skip_decision(strict, hol_stamp())
}

fn assert_fixture(path: &Path) {
    assert!(
        path.is_file(),
        "statement fixture is missing: {} (T11.70 requires it)",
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

fn run_gate(work_name: &str, args: &[&Path]) -> Option<(Output, String)> {
    let root = repo();
    let stamp = stamp_or_skip(strict_mode())?;
    let script = root.join("tools/run_go_addmulvvw_concrete_gate.sh");
    assert!(
        script.is_file(),
        "gate driver is missing: {}",
        script.display()
    );
    let work = std::env::temp_dir().join(format!(
        "tekmerion-spec-gate-{}-{work_name}",
        std::process::id()
    ));
    let capmem = cap_mem();
    let mut cmd = Command::new(&script);
    for a in args {
        cmd.arg(a);
    }
    let out = cmd
        .current_dir(&root)
        .env("HOL_LIGHT_DIR", &stamp)
        .env("WORKDIR", &work)
        .env("CAPMEM", &capmem)
        .output()
        .unwrap_or_else(|e| panic!("running {}: {e}", script.display()));
    let text = combined(&out);
    let _ = fs::remove_dir_all(&work);
    Some((out, text))
}

/// One gate run drives every T11.69/T11.70 acceptance control.
#[test]
fn spec_gate_refutes_r2_witnesses_r3_and_refuses_m16() {
    let root = repo();
    let r2 = root.join("research/specs/go-addmulvvw-statement-r2.txt");
    let r3 = root.join("research/specs/go-addmulvvw-statement-r3.txt");
    let fact = root.join("research/specs/go-addmulvvw-dispatch.tsv");
    assert_fixture(&r2);
    assert_fixture(&r3);
    assert_fixture(&fact);

    let Some((out, text)) = run_gate("selfcheck", &[Path::new("--selfcheck"), &r2, &r3]) else {
        return;
    };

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
    // (c) The concrete-only path is capped at L2, and L5 never prints.
    assert!(
        text.contains("SELFCHECK concrete-only(r3) assurance=L2"),
        "the concrete-only evaluation did not report L2:\n{text}"
    );
    assert!(
        !text.contains("assurance=L5"),
        "a verdict printed L5, which this gate must never reach:\n{text}"
    );
    // (c') The structural path reaches L4 only through the kernel theorem and
    // the decoded dispatch fact.
    assert!(
        text.contains("SELFCHECK structure(r3) = ACCEPT(assurance=L4)"),
        "the structural path did not reach L4:\n{text}"
    );
    assert!(
        text.contains("PARTITION_THEOREM_DIGEST") && text.contains("hyps=0 mask=[1;2;3]"),
        "the partition theorem digest/hyps/mask was not printed:\n{text}"
    );
    assert!(
        text.contains("obligation_i=kernel_theorem obligation_ii=decoded"),
        "the two obligations were not reported separately:\n{text}"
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
}

/// T11.70: the kernel theorem is the evidence; the word, atom and path escapes
/// are closed and every before/after is reported.
#[test]
fn spec_gate_closes_word_atom_and_path_escapes() {
    let root = repo();
    let r3 = root.join("research/specs/go-addmulvvw-statement-r3.txt");
    let fact = root.join("research/specs/go-addmulvvw-dispatch.tsv");
    assert_fixture(&r3);
    assert_fixture(&fact);

    let Some((out, text)) = run_gate("escapes", &[Path::new("--selftest-escapes"), &r3]) else {
        return;
    };

    assert!(
        out.status.success(),
        "the escapes self-test did not succeed (status {:?}):\n{text}",
        out.status.code()
    );
    assert!(
        text.contains("=== ESCAPES_SELFTEST_OK ==="),
        "the escapes self-test did not report OK:\n{text}"
    );

    // (A) The partition theorem exists with the required stamp and digest.
    assert!(
        text.contains("ESCAPE obligation_i_theorem = PROVEN"),
        "the partition theorem was not proved:\n{text}"
    );
    assert!(
        text.contains("hyps=0 mask=[1;2;3]"),
        "the partition theorem did not carry hyps=0 / mask [1;2;3]:\n{text}"
    );
    assert!(
        text.contains("digest=sha256:"),
        "the partition theorem digest was not printed:\n{text}"
    );
    assert!(
        text.contains("ESCAPE assurance = L4"),
        "the theorem did not raise the assurance to L4:\n{text}"
    );

    // (B) M17 word truncation: the old reading is refused for overlap at b = 1;
    // the truncated reading is equivalent, backed by 257 MOD 256 = 1.
    assert!(
        text.contains("ESCAPE M17_old = REFUSED") && text.contains("overlap at b = 1"),
        "the old interpretation of word 257 was not shown to differ:\n{text}"
    );
    assert!(
        text.contains("ESCAPE M17_new = ACCEPT(equivalent)")
            && text.contains("257 MOD 256 = 1")
            && text.contains("theorem_matches_baseline=true"),
        "word 257 was not handled by 8-bit truncation and proved equivalent:\n{text}"
    );

    // (C) The look-alike atom with a different state operand is refused by name.
    assert!(
        text.contains("ESCAPE atom_lookalike = REFUSED")
            && text.contains("not exactly")
            && text.contains("state or memory operand differs"),
        "the look-alike dispatch atom was not refused by name:\n{text}"
    );

    // (D) Obligation (ii): absent and wrong-byte facts are refused by name.
    assert!(
        text.contains("ESCAPE obligation_ii_absent = REFUSED")
            && text.contains("no decoded dispatch fact supplied"),
        "a missing dispatch fact was not refused at obligation (ii):\n{text}"
    );
    assert!(
        text.contains("ESCAPE obligation_ii_wrong_byte = REFUSED") && text.contains("names byte 2"),
        "a wrong-byte dispatch fact was not refused at obligation (ii):\n{text}"
    );
    // The partition theorem alone refuses M16 (the theorem is the evidence).
    assert!(
        text.contains("ESCAPE M16_theorem = REFUSED"),
        "the kernel theorem did not refuse M16:\n{text}"
    );
    // L5 stays unreachable.
    assert!(
        text.contains("ESCAPE L5 = UNREACHABLE"),
        "L5 was reported reachable:\n{text}"
    );
}

/// **TEMPORARY SOURCE GUARD — not a proof.**  It is a cheap string check (no
/// HOL image needed) that fails if the exhaustive-domain walk, the kernel
/// theorem, the M16/M17/M18 mutants, the dispatch fact, or the L4/L5 assurance
/// discipline is removed from the source.  It detects the removal of a line;
/// it does not establish that the gate behaves as that line suggests.  The
/// behavioural tests above are the evidence whenever an image is available.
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
    // T11.70.1: the kernel partition theorem and its digest.
    assert!(
        gate.contains("partition_theorem_of") && gate.contains("ARITH_RULE tm"),
        "the kernel partition theorem must be proved (ARITH_RULE)"
    );
    assert!(
        gate.contains("theorem_hyps=0 theorem_mask=[1;2;3]"),
        "the partition summary must record hyps=0 and mask [1;2;3]"
    );
    // T11.70.2: word literals are truncated to 8 bits, with M17.
    assert!(
        gate.contains("n mod 256") && gate.contains("m17_word_truncation"),
        "8-bit word truncation and M17 must be present"
    );
    // T11.70.3: the exact dispatch atom, with M18.
    assert!(
        gate.contains("is_exact_read_atom") && gate.contains("m18_alien_state"),
        "exact dispatch-atom matching and M18 must be present"
    );
    // T11.70.4: the decoded dispatch fact and the two named obligations.
    assert!(
        gate.contains("--dispatch-fact") && gate.contains("obligation (ii) path correspondence"),
        "obligation (ii) must require the decoded dispatch fact"
    );
    // The assurance level is derived; L4 requires the theorem, L5 is unreachable.
    assert!(
        gate.contains("let assurance_of ~structured ~arith_decided ~machine_nonvacuous"),
        "the assurance level must be derived from what was evaluated"
    );
    assert!(
        gate.contains("if n >= 4 then \"L4\""),
        "assurance_name must map anything at or above L4 back to L4"
    );
    assert!(
        !gate.contains("\"L5\""),
        "the gate must not be able to print L5"
    );
}

// ---------------------------------------------------------------------------
// T11.70.5: the mode switch (strict vs lenient)
// ---------------------------------------------------------------------------

/// The parser is total over the documented spellings and refuses a typo rather
/// than guessing; an empty value means lenient.
#[test]
fn the_strict_mode_switch_parses_only_documented_values() {
    assert!(!parse_mode(None).unwrap());
    for lenient in ["", "0", "false", "LENIENT", " lenient "] {
        assert!(!parse_mode(Some(lenient)).unwrap(), "{lenient:?}");
    }
    for strict in ["1", "true", "STRICT", " strict "] {
        assert!(parse_mode(Some(strict)).unwrap(), "{strict:?}");
    }
    assert!(parse_mode(Some("yes")).is_err());
    assert!(parse_mode(Some("on")).is_err());
}

/// Strict with a deliberately absent image is a hard failure.
#[test]
#[should_panic(expected = "FAIL (strict)")]
fn strict_mode_fails_when_the_image_is_absent() {
    let _ = stamp_or_skip_decision(true, None);
}

/// Lenient with the same absence is an explicit skip, not a failure.
#[test]
fn lenient_mode_skips_when_the_image_is_absent() {
    assert!(stamp_or_skip_decision(false, None).is_none());
}

/// Child of the environment-wiring test.  It checks only the stamp decision, so
/// it never needs the image to be valid.
#[test]
fn mode_switch_probe() {
    let _ = stamp_or_skip(strict_mode());
}

/// End-to-end wiring: a wrong `HOL_LIGHT_DIR` fails under strict and skips
/// under lenient.  This runs the test binary again with a controlled
/// environment, so it does not race the other tests over process-global vars.
#[test]
fn the_mode_switch_is_wired_to_the_environment() {
    let exe = std::env::current_exe().expect("the test executable path");
    let wrong = std::env::temp_dir().join("tekmerion-hol-image-that-does-not-exist");
    let probe = |mode: Option<&str>| {
        let mut cmd = Command::new(&exe);
        cmd.args([
            "--exact",
            "mode_switch_probe",
            "--test-threads=1",
            "--nocapture",
        ])
        .env("HOL_LIGHT_DIR", &wrong)
        .current_dir(repo());
        if let Some(mode) = mode {
            cmd.env(MODE_ENV, mode);
        } else {
            cmd.env_remove(MODE_ENV);
        }
        let out = cmd.output().expect("spawning the spec-gate test binary");
        (out.status.success(), combined(&out))
    };

    let (ok, report) = probe(Some("strict"));
    assert!(
        !ok,
        "strict mode with a wrong image path must fail, not pass silently:\n{report}"
    );
    assert!(
        report.contains("FAIL (strict)"),
        "strict mode must name the hard failure:\n{report}"
    );

    let (ok, report) = probe(None);
    assert!(
        ok,
        "lenient mode with a wrong image path must skip, not fail:\n{report}"
    );
    assert!(
        report.contains("SKIP (lenient)"),
        "lenient mode must print the skip reason:\n{report}"
    );
}
