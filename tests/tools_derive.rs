//! Integration tests for step derivation, disassembly and the x86 emitter.
//!
//! These replace `tools/test_derive_steps.py` and `tools/test_x86_support.py`.
//! The fast tests need no HOL Light and no benchmark tree; the real-object tests
//! skip themselves when `.bench/s2n-bignum` is absent.

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Mutex, MutexGuard};

use tekmerion::tools::derive::{self, Form, InstructionSemantics, Step};
use tekmerion::tools::{disasm, emit, guard};

fn steps(rows: &[(&str, &str)]) -> Vec<Step> {
    rows.iter()
        .enumerate()
        .map(|(i, (mnemonic, operands))| Step {
            index: i + 1,
            mnemonic: (*mnemonic).to_string(),
            operands: operands.split_whitespace().map(|o| o.to_string()).collect(),
            raw: String::new(),
            address: 0,
        })
        .collect()
}

fn x86(rows: &[(&str, &str)]) -> Vec<usize> {
    derive::derive_accumulate_with(&steps(rows), &derive::x86_semantics())
}

fn repo() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn s2n() -> PathBuf {
    repo().join(".bench/s2n-bignum")
}

// ---------------------------------------------------------------------------
// Unit tests on hand-built machine-code fixtures
// ---------------------------------------------------------------------------

#[test]
fn hand_built_carry_chain() {
    // Known answer: a three-deep carry chain plus a flag consumer.
    let exec_steps = steps(&[
        ("ldp", "x4 x5 [x1]"),
        ("ldp", "x6 x7 [x2]"),
        ("adds", "x4 x4 x6"), // 3: carry-out consumed by 4
        ("adcs", "x5 x5 x7"), // 4: carry-in from 3, carry-out to 5
        ("sbcs", "x8 x8 x9"), // 5: carry-in from 4, carry-out to 6
        ("csetm", "x10 cc"),  // 6: consumes the carry flag
        ("stp", "x4 x5 [x0]"),
        ("ret", ""),
    ]);
    assert_eq!(derive::derive_accumulate(&exec_steps), vec![3, 4, 5]);
}

#[test]
fn carry_materialisation_is_excluded() {
    // `ADC Xd, XZR, XZR` only materialises the flag; it is not a digit sum.
    let exec_steps = steps(&[
        ("adds", "x4 x4 x6"),    // carry-out consumed by 2
        ("adc", "x3 xzr xzr"),   // zero sources -> excluded
        ("csel", "x4 x4 x6 cc"), // also consumes the flag
    ]);
    assert_eq!(derive::derive_accumulate(&exec_steps), vec![1]);
}

#[test]
fn flag_writer_without_consumer_is_excluded() {
    let exec_steps = steps(&[
        ("adds", "x4 x4 x6"), // flags are never read
        ("ldp", "x7 x8 [x1]"),
        ("stp", "x4 x4 [x0]"),
    ]);
    assert!(derive::derive_accumulate(&exec_steps).is_empty());
}

#[test]
fn compare_writing_xzr_is_excluded() {
    // A compare whose flag only masks a value is not a carry-chain link.
    let exec_steps = steps(&[
        ("cmp", "x2 #0x0"),
        ("csetm", "x2 ne"),
        ("subs", "x4 x2 x4"), // carry-in from 1 (not a carry read), out to 4
        ("csel", "x4 x4 x4 cc"),
    ]);
    assert_eq!(derive::derive_accumulate(&exec_steps), vec![3]);
}

#[test]
fn flag_only_adcs_and_sbcs_xzr_are_chain_links() {
    // Regression: `CMN`/`ADCS XZR` select with a flag but write no value.
    let exec_steps = steps(&[
        ("cmp", "x5 x4"),       // 1: flag-only, no destination
        ("sbcs", "xzr x9 xzr"), // 2: flag-only, XZR destination
        ("adcs", "xzr x3 xzr"), // 3: carry in from 2, out to 5
        ("csel", "x4 x4 xzr ne"),
        ("adcs", "x5 x5 x4"), // 5: the register write the chain reaches
        ("csel", "x5 x5 x4 eq"),
    ]);
    assert_eq!(derive::derive_accumulate(&exec_steps), vec![1, 2, 3, 5]);
}

#[test]
fn flag_only_step_is_excluded_when_it_feeds_no_register_write() {
    // A flag-only link whose chain ends in a predicate takes no relation.
    let exec_steps = steps(&[
        ("cmp", "x5 #0x0"), // 1: chain ends at a mask, not a write
        ("csetm", "x4 ne"),
        ("eor", "x5 x5 x4"),
        ("stp", "x5 x6 [x0]"),
    ]);
    assert!(derive::derive_accumulate(&exec_steps).is_empty());
}

#[test]
fn flag_only_carry_materialisation_is_excluded() {
    // `ADCS XZR, XZR, XZR` widens the flag; it constrains no word.
    let exec_steps = steps(&[
        ("adcs", "xzr xzr xzr"), // no real register source -> excluded
        ("adcs", "x3 x3 xzr"),
        ("csetm", "x4 ne"),
    ]);
    assert_eq!(derive::derive_accumulate(&exec_steps), vec![2]);
}

#[test]
fn no_flag_consumers_yields_empty() {
    let exec_steps = steps(&[
        ("adds", "x4 x4 x6"),
        ("ldp", "x7 x8 [x1]"),
        ("stp", "x4 x5 [x0]"),
        ("ret", ""),
    ]);
    assert!(derive::derive_accumulate(&exec_steps).is_empty());
}

#[test]
fn ungrounded_carry_in_is_excluded() {
    // ADC/SBC with no preceding flag writer has no carry dataflow to use.
    let exec_steps = steps(&[
        ("adc", "x4 x4 x6"),
        ("sbc", "x5 x5 x7"),
        ("csel", "x4 x4 x6 cc"),
    ]);
    assert!(derive::derive_accumulate(&exec_steps).is_empty());
}

#[test]
fn reader_is_transparent_adds_adc_adcs() {
    // D1 regression: an intervening ADC reads but does not kill C.
    let exec_steps = steps(&[
        ("adds", "x4 x4 x6"), // 1: defines C
        ("adc", "x5 x5 x7"),  // 2: reads C, leaves it unchanged
        ("adcs", "x8 x8 x9"), // 3: reads the same C, writes a new one
        ("csetm", "x10 cc"),  // 4: consumes the final carry
    ]);
    assert_eq!(derive::derive_accumulate(&exec_steps), vec![1, 2, 3]);
}

#[test]
fn writer_kills_carry_out_chain() {
    // A flag *writer* genuinely kills an earlier carry-out.
    let exec_steps = steps(&[
        ("adds", "x4 x4 x6"), // 1: C is overwritten by 2 before any reader
        ("cmp", "x2 #0x0"),   // 2: a genuine writer, kills 1's carry-out
        ("adcs", "x8 x8 x9"), // 3: carry-in from 2
        ("csetm", "x10 cc"),  // 4: consumes 3's carry-out
    ]);
    assert_eq!(derive::derive_accumulate(&exec_steps), vec![2, 3]);
}

#[test]
fn no_accumulate_instructions_yields_empty() {
    let exec_steps = steps(&[
        ("ldp", "x4 x5 [x1]"),
        ("orr", "x3 x4 x5"),
        ("and", "x3 x3 #0xffffffff"),
        ("mov", "x9 #0x1"),
        ("stp", "x4 x5 [x0]"),
        ("ret", ""),
    ]);
    assert!(derive::derive_accumulate(&exec_steps).is_empty());
}

#[test]
fn unknown_mnemonic_is_not_a_candidate() {
    assert!(derive::derive_accumulate(&steps(&[("frobnicate", "x4 x5 x6")])).is_empty());
}

#[test]
fn custom_semantics_is_honoured() {
    let mut sem = derive::default_semantics();
    sem.insert(
        "vadds",
        InstructionSemantics {
            form: Some(Form::Add),
            dest: Some(0),
            sources: &[1, 2],
            reads_carry: false,
            writes_carry: true,
            reads_flags: false,
            self_carry_materialisation: false,
            always_link: false,
        },
    );
    let exec_steps = steps(&[("vadds", "x4 x4 x6"), ("csel", "x4 x4 x6 cc")]);
    assert_eq!(derive::derive_accumulate_with(&exec_steps, &sem), vec![1]);
}

// ---------------------------------------------------------------------------
// Real machine code: list-level comparison with the human tactic calls
// ---------------------------------------------------------------------------

/// Every step number named by an `ARM_ACCSTEPS_TAC` call, as a set-union.
fn human_union(proof: &Path) -> Vec<usize> {
    let src = fs::read_to_string(proof).unwrap();
    let mut out: BTreeSet<usize> = BTreeSet::new();
    let mut search = 0;
    while let Some(rel) = src[search..].find("ARM_ACCSTEPS_TAC") {
        let at = search + rel;
        let after = &src[at + "ARM_ACCSTEPS_TAC".len()..];
        let bytes = after.as_bytes();
        let mut i = 0;
        while i < bytes.len() && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        while i < bytes.len() && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_') {
            i += 1;
        }
        while i < bytes.len() && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        if i < bytes.len() && bytes[i] == b'[' {
            let end = after[i..].find(']').unwrap();
            for part in after[i + 1..i + end].split(';') {
                if let Ok(n) = part.trim().parse::<usize>() {
                    out.insert(n);
                }
            }
        } else if i < bytes.len() && bytes[i] == b'(' {
            let end = after[i..].find(')').unwrap();
            let inner = &after[i + 1..i + end];
            if let Some((lo, hi)) = inner.split_once("--") {
                let lo: usize = lo.trim().parse().unwrap();
                let hi: usize = hi.trim().parse().unwrap();
                for n in lo..=hi {
                    out.insert(n);
                }
            }
        }
        search = at + 1;
    }
    out.into_iter().collect()
}

static PROOF_ACCESS_LOCK: Mutex<()> = Mutex::new(());

fn proof_access() -> PathBuf {
    repo().join("tools/proof_access.py")
}

/// Serializes proof access in this test binary and restores the default-deny
/// lock on drop, including when a test panics while unlocked.
struct ProofAccessGuard {
    _guard: MutexGuard<'static, ()>,
}

impl ProofAccessGuard {
    fn acquire() -> ProofAccessGuard {
        ProofAccessGuard {
            _guard: PROOF_ACCESS_LOCK.lock().unwrap_or_else(|e| e.into_inner()),
        }
    }
}

impl Drop for ProofAccessGuard {
    fn drop(&mut self) {
        let out = Command::new("python3")
            .arg(proof_access())
            .arg("relock")
            .current_dir(repo())
            .output();
        if let Ok(out) = out {
            if !out.status.success() {
                eprintln!(
                    "proof_access relock failed: {}",
                    String::from_utf8_lossy(&out.stderr)
                );
            }
        }
    }
}

fn assert_locked() {
    let status = Command::new("python3")
        .arg(proof_access())
        .arg("status")
        .current_dir(repo())
        .output()
        .unwrap_or_else(|e| panic!("running proof_access status: {e}"));
    assert!(status.status.success(), "proof_access status failed");
    assert!(
        String::from_utf8_lossy(&status.stdout).contains("\"locked\": true"),
        "the proof tree must be locked; status: {}",
        String::from_utf8_lossy(&status.stdout)
    );
}

/// Logged temporary unlock with a temporary exposure log; Drop always re-locks.
struct ProofUnlock {
    log: PathBuf,
    _access: ProofAccessGuard,
}

impl ProofUnlock {
    fn acquire(dir: &Path, reason: &str) -> ProofUnlock {
        let access = ProofAccessGuard::acquire();
        let log = dir.join("proof-consultations.jsonl");
        let _ = fs::remove_file(&log);
        let out = Command::new("python3")
            .arg(proof_access())
            .arg("--log")
            .arg(&log)
            .arg("unlock")
            .arg("--reason")
            .arg(reason)
            .arg("--operator")
            .arg("test-suite")
            .current_dir(repo())
            .output()
            .unwrap_or_else(|e| panic!("running proof_access unlock: {e}"));
        assert!(
            out.status.success(),
            "proof_access unlock failed: {}\n{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
        let text = fs::read_to_string(&log).expect("read temporary exposure log");
        let records: Vec<&str> = text.lines().filter(|l| !l.trim().is_empty()).collect();
        assert_eq!(records.len(), 1, "one exposure record is required");
        assert!(records[0].contains("\"human_proof_access\":true"));
        assert!(records[0].contains("\"operator\":\"test-suite\""));
        ProofUnlock {
            log,
            _access: access,
        }
    }
}

impl Drop for ProofUnlock {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.log);
    }
}

#[test]
fn real_object_derivation_matches_the_reference_lists() {
    if !s2n().join("arm/p256").is_dir() {
        eprintln!(
            "skipping: {} is absent (the s2n-bignum bench is not checked in)",
            s2n().join("arm/p256").display()
        );
        return;
    }
    for op in ["add", "sub", "neg"] {
        let obj = s2n().join(format!("arm/p256/bignum_{op}_p256.o"));
        if !obj.exists() {
            eprintln!("skipping: {} is absent", obj.display());
            return;
        }
    }
    let dir = std::env::temp_dir().join(format!(
        "tekmerion-tools-derive-{}-proof",
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("create temporary exposure dir");
    let results = {
        let _unlock =
            ProofUnlock::acquire(&dir, "unit test: step derivation reference list comparison");
        let mut results = Vec::new();
        for op in ["add", "sub", "neg"] {
            let obj = s2n().join(format!("arm/p256/bignum_{op}_p256.o"));
            let steps_list = disasm::disassemble(&obj, None, None).expect("disassembly");
            let derived = derive::derive_accumulate(&steps_list);
            let human = human_union(&s2n().join(format!("arm/proofs/bignum_{op}_p256.ml")));
            results.push((op, derived, human));
        }
        results
    };
    assert_locked();
    let _ = fs::remove_dir_all(&dir);

    for (op, derived, human) in results {
        // Derived steps must all exist and be genuinely accumulating instructions.
        assert!(
            derived.iter().all(|n| human.contains(n)),
            "{op}: derived {derived:?} not within human {human:?}"
        );
        assert!(!derived.is_empty(), "empty derivation for {op}");

        if op == "sub" {
            // The human sub proof uses blanket ranges (1--8) and (10--17); the
            // derived set is the carry-chain subset.
            assert_eq!(derived, vec![3, 4, 7, 8, 10, 12, 13, 15]);
            assert!(derived.len() < human.len());
        } else {
            assert_eq!(
                derived, human,
                "{op} derivation differs from the human list"
            );
        }
    }
}

// ---------------------------------------------------------------------------
// x86 flag mapping and materialisation
// ---------------------------------------------------------------------------

#[test]
fn x86_sub_flag_is_borrow_and_arm_is_no_borrow() {
    let meaning = derive::x86_cf_meaning();
    for op in ["sub", "sbb", "neg", "cmp"] {
        assert!(
            meaning[op].contains("borrow"),
            "{op} must document the borrow meaning"
        );
    }
    assert!(meaning["adc"].contains("carry"));

    let sem = derive::x86_semantics();
    assert!(sem["sbb"].reads_carry);
    assert!(!sem["sub"].reads_carry);
    assert!(sem["sub"].writes_carry);
}

#[test]
fn x86_adc_self_add_is_a_doubling_step_not_materialisation() {
    // Canonical semantics: `ADC r,r` is `2r + CF`, a real doubling step, so it is
    // kept in the accumulate set. Only `SBB r,r` (`-CF`) materialises the flag.
    assert_eq!(
        x86(&[
            ("add", "rax rbx"),   // 1: carry-out consumed by 2
            ("adc", "rdx rdx"),   // 2: 2*rdx + CF -> kept
            ("sbb", "rcx rdx"),   // 3: reads the carry, writes a digit
            ("mov", "[rdi] rcx"), // 4
        ]),
        vec![1, 2, 3]
    );
}

#[test]
fn x86_sbb_self_sub_is_carry_materialisation() {
    // `SBB r,r` is `-CF`: it copies the flag and sums no two digits, so it is
    // excluded from the accumulate set.
    assert_eq!(
        x86(&[
            ("add", "rax rbx"),   // 1: carry-out consumed by 2
            ("sbb", "rdx rdx"),   // 2: materialisation -> excluded
            ("sbb", "rcx rdx"),   // 3: reads the carry, writes a digit
            ("mov", "[rdi] rcx"), // 4
        ]),
        vec![1, 3]
    );
}

#[test]
fn x86_stc_grounds_the_first_carry_in() {
    assert_eq!(
        x86(&[
            ("stc", ""),          // 1: defines CF = 1, no value
            ("mov", "rax [rsi]"), // 2
            ("adc", "rax [rdx]"), // 3: carry-in from 1
            ("mov", "[rdi] rax"), // 4
        ]),
        vec![3]
    );
}

#[test]
fn x86_neg_is_a_value_link_but_is_dropped_by_the_emitter() {
    let rows = [
        ("neg", "rax"),       // 1: CF = (rax != 0), read by 2
        ("sbb", "rcx rdx"),   // 2
        ("mov", "[rdi] rcx"), // 3
    ];
    let derived = x86(&rows);
    assert!(derived.contains(&1) && derived.contains(&2));
    assert_eq!(emit::accumulate_set(&steps(&rows)), vec![2]);
}

#[test]
fn x86_logical_form_is_a_chain_boundary_not_a_digit() {
    assert_eq!(
        x86(&[
            ("add", "rax rbx"),   // 1: value link (always_link)
            ("and", "rdx rsi"),   // 2: clears CF; not an add/sub form
            ("adc", "rcx rdx"),   // 3: carry-in grounded by 2
            ("mov", "[rdi] rcx"), // 4
        ]),
        vec![1, 3]
    );
}

#[test]
fn arm_table_is_unchanged_by_the_x86_work() {
    let arm = derive::default_semantics();
    assert!(arm["sbcs"].reads_carry);
    assert!(!arm["adds"].always_link);
    assert!(derive::x86_semantics()["adc"].always_link);
}

// ---------------------------------------------------------------------------
// Real x86 objects: trimming, entry and derivation
// ---------------------------------------------------------------------------

fn x86_object(family: &str, op: &str) -> PathBuf {
    s2n()
        .join("x86")
        .join(family)
        .join(format!("bignum_{op}_{family}.o"))
}

#[test]
fn x86_endbr64_is_trimmed_and_addresses_are_trimmed_relative() {
    if !s2n().join("x86/p384").is_dir() {
        eprintln!(
            "skipping: {} is absent (the s2n-bignum bench is not checked in)",
            s2n().join("x86/p384").display()
        );
        return;
    }
    let steps_x86 = disasm::disassemble(&x86_object("p384", "add"), None, None).unwrap();
    // define_trimmed drops the four-byte ENDBR64, so the first word is MOV.
    assert_eq!(steps_x86[0].mnemonic, "mov");
    assert_eq!(steps_x86[0].address, 0);
    assert_eq!(steps_x86.len(), 42);
}

#[test]
fn x86_entry_offset_skips_the_push_prologue() {
    if !s2n().join("x86/p521").is_dir() {
        eprintln!(
            "skipping: {} is absent (the s2n-bignum bench is not checked in)",
            s2n().join("x86/p521").display()
        );
        return;
    }
    let full = disasm::disassemble(&x86_object("p521", "add"), None, None).unwrap();
    let first: Vec<&str> = full.iter().take(3).map(|s| s.mnemonic.as_str()).collect();
    assert_eq!(first, vec!["push", "push", "stc"]);
    let entered = disasm::enter_at(full, 3).unwrap();
    assert_eq!(entered[0].mnemonic, "stc");
    assert_eq!(entered[0].index, 1);
    assert_eq!(entered[0].address, 3);
}

#[test]
fn x86_real_accumulate_sets() {
    if !s2n().join("x86/p384").is_dir() {
        eprintln!(
            "skipping: {} is absent (the s2n-bignum bench is not checked in)",
            s2n().join("x86/p384").display()
        );
        return;
    }
    let expected: [(&str, &str, Vec<usize>); 3] = [
        (
            "p384",
            "sub",
            vec![2, 4, 6, 8, 10, 12, 17, 18, 20, 25, 27, 29, 31],
        ),
        ("p384", "neg", vec![19, 20, 21, 22, 23, 24]),
        ("p521", "neg", vec![]),
    ];
    for (family, op, want) in expected {
        let obj = x86_object(family, op);
        if !obj.exists() {
            eprintln!("skipping: {} is absent", obj.display());
            return;
        }
        let steps_x86 = disasm::disassemble(&obj, None, None).unwrap();
        let got = emit::accumulate_set(&steps_x86);
        assert_eq!(got, want, "{family}/{op}");
    }
}

// ---------------------------------------------------------------------------
// Held-out refusal
// ---------------------------------------------------------------------------

#[test]
fn x86_emitter_refuses_heldout() {
    for task in [
        "x86.bignum_add_p25519.BIGNUM_ADD_P25519_CORRECT",
        "x86.bignum_sub_p256k1.BIGNUM_SUB_P256K1_CORRECT",
        "x86.bignum_neg_sm2.BIGNUM_NEG_SM2_CORRECT",
    ] {
        let rest = task.split_once('_').unwrap().1;
        let op = rest.split_once('_').unwrap().0;
        assert!(
            emit::build_x86(op, task, &guard::develop_policy(), &repo()).is_err(),
            "{task} was not refused"
        );
    }
}

// ---------------------------------------------------------------------------
// T11.27.1: the emitted accumulate set is the decoded set
// ---------------------------------------------------------------------------

/// The six published anchors.  Each is a variable-length add/sub whose close is
/// lift-based: it simulates with `*_STEPS_TAC` and must emit no accumulator list.
const ARITHMETIC_ANCHORS: [(&str, &str, &str); 6] = [
    ("arm", "add", "arm.bignum_add.BIGNUM_ADD_CORRECT"),
    ("arm", "sub", "arm.bignum_sub.BIGNUM_SUB_CORRECT"),
    ("x86", "add", "x86.bignum_add.BIGNUM_ADD_CORRECT"),
    ("x86", "sub", "x86.bignum_sub.BIGNUM_SUB_CORRECT"),
    ("x86", "add", "x86.bignum_add.BIGNUM_ADD_WINDOWS_CORRECT"),
    ("x86", "sub", "x86.bignum_sub.BIGNUM_SUB_WINDOWS_CORRECT"),
];

fn build_info(arch: &str, op: &str, task: &str) -> (Vec<usize>, String, String) {
    let policy = guard::develop_policy();
    if arch == "x86" {
        let info = emit::build_x86(op, task, &policy, &repo()).expect("x86 build");
        (info.accumulate, info.tactic, info.objrel)
    } else {
        let info = emit::build_arm(op, task, &policy, &repo()).expect("arm build");
        (info.accumulate, info.tactic, info.objrel)
    }
}

#[test]
fn the_emitted_accumulate_set_equals_the_decoded_set() {
    if !s2n().join("arm/p256").is_dir() || !s2n().join("x86/p384").is_dir() {
        eprintln!("skipping: the s2n-bignum bench is not checked in");
        return;
    }

    // Fixed-width carried add/sub: the close passes the decoded carry chain to
    // the accumulator tactic, so the emitted set must be exactly the decoded set.
    for (arch, op, task) in [
        ("arm", "add", "arm.bignum_add_p256.BIGNUM_ADD_P256_CORRECT"),
        ("arm", "sub", "arm.bignum_sub_p256.BIGNUM_SUB_P256_CORRECT"),
        ("x86", "add", "x86.bignum_add_p384.BIGNUM_ADD_P384_CORRECT"),
        ("x86", "sub", "x86.bignum_sub_p384.BIGNUM_SUB_P384_CORRECT"),
    ] {
        let (accumulate, _tactic, objrel) = build_info(arch, op, task);
        let object = s2n().join(&objrel);
        let steps = disasm::disassemble(&object, None, None).expect("disassembly");
        let decoded = emit::decoded_accumulate_set(arch, &steps);
        assert!(
            !accumulate.is_empty(),
            "{task}: a carried close emitted no accumulate set"
        );
        emit::check_accumulate_contract(task, &accumulate, &decoded)
            .unwrap_or_else(|e| panic!("{e}"));
    }

    // The six anchors are lift-based: no accumulator list is emitted, and the
    // decoded set for such a close is empty.
    for (arch, op, task) in ARITHMETIC_ANCHORS {
        let (accumulate, tactic, _objrel) = build_info(arch, op, task);
        assert!(
            accumulate.is_empty(),
            "{task}: lift close emitted an accumulate set {accumulate:?}"
        );
        let emitted = emit::emitted_accumulate_sets(&tactic)
            .expect("the lift close's rendered tactic parses");
        assert!(
            emitted.iter().all(|set| set.is_empty()),
            "{task}: lift close emitted an accumulator list {emitted:?}"
        );
        emit::check_accumulate_contract(task, &emitted.concat(), &[])
            .unwrap_or_else(|e| panic!("{e}"));
    }

    // The madd inner body: decoded `[3;5;6;7]` (mul, adds, adcs, adc), not the
    // contiguous `[1..9]` the old body decomposition emitted.
    let object = s2n().join("arm/generic/bignum_madd.o");
    let steps = disasm::disassemble(&object, None, None).expect("madd disassembly");
    let plan = emit::shape::analyze_loop(&steps, "arm")
        .expect("plan")
        .expect("madd has a loop plan");
    let registers = emit::plan_accumulator_registers(&plan);
    let decoded = emit::decoded_madd_accumulate("arm", &steps, &registers);
    let pair = plan.nested.first().expect("madd has a nested loop");
    let inner = &plan.phases[pair.inner];
    let from = inner.head_step + 1;
    let inner_set: Vec<usize> = decoded
        .iter()
        .copied()
        .filter(|n| *n >= from && *n <= inner.tail_step)
        .map(|n| n - from + 1)
        .collect();
    assert_eq!(inner_set, vec![3, 5, 6, 7], "madd inner accumulate set");
    emit::check_accumulate_contract("madd-inner", &inner_set, &[3, 5, 6, 7])
        .expect("madd inner set is the decoded set");

    // T11.29.6: the madd prologue carries the top-word `adc x8,xzr,xzr` at
    // `pc+0x1c`, so its decoded set is `[2;3;4]` (adds, adcs, adc), not `[2;3]`.
    // The old download filtered the materialisation out and left the initial
    // `ARM_ACCSIM_TAC` without the third accumulator word.
    let outer = &plan.phases[pair.outer];
    let pro_from = outer.head_step + 1;
    let pro_to = inner.head_step;
    let prologue_set: Vec<usize> = decoded
        .iter()
        .copied()
        .filter(|n| *n >= pro_from && *n <= pro_to)
        .map(|n| n - pro_from + 1)
        .collect();
    assert_eq!(
        prologue_set,
        vec![2, 3, 4],
        "madd prologue accumulate set includes the top-word adc"
    );
    // The lever contract must catch the class this defect belongs to: an emitted
    // set that omits the top word is drift against the decoded `[2;3;4]`.
    emit::check_accumulate_contract("madd-prologue", &prologue_set, &[2, 3, 4])
        .expect("madd prologue set is the decoded set");
    assert!(
        emit::check_accumulate_contract("madd-prologue", &[2, 3], &prologue_set).is_err(),
        "the lever refuses a prologue set missing the top-word adc"
    );

    // XCII.159: the madd arm now emits the generated shared candidate instead
    // of refusing. The candidate is the outer-loop rule over the lowered
    // positional invariant (with the addend bound) plus the inner `P*` recursion;
    // it is not a routine-specific proof. The decoded inner set `[3;5;6;7]`
    // asserted above is also the set the emitter's rendered obligation block
    // carries: `check_rendered_accumulate` rejects any drift before the arm
    // returns, so a successful build is the contract's success.
    let info = emit::build_arm(
        "madd",
        "arm.bignum_madd.BIGNUM_MADD_CORRECT",
        &guard::develop_policy(),
        &repo(),
    )
    .expect("madd emits the generated shared candidate");
    let tactic = &info.tactic;
    assert!(
        tactic.contains("ENSURES_WHILE_UP_TAC `p:num` `pc + 0x10` `pc + 0x84`"),
        "the outer loop rule is emitted over the decoded geometry: {tactic}"
    );
    assert!(
        tactic.contains("ENSURES_WHILE_PADOWN_TAC") && tactic.contains("read X10 s = word p"),
        "the inner `P*` recursion is emitted: {tactic}"
    );
    assert!(
        tactic.contains("c < 2 EXP (64 * p)"),
        "the addend bound is an invariant conjunct: {tactic}"
    );
    assert!(
        !tactic.contains("[1;2;3;4;5;6;7;8;9]"),
        "the over-broad contiguous [1..9] literal is not emitted: {tactic}"
    );

    // XCII.160: the exit branch stitches the in-answer library algebra instead
    // of stopping at the decoded simulation. The marker makes `emit` inline the
    // proved lemmas; the answer must carry them (proved from the prelude) and
    // reference no artifact.
    assert!(
        tactic.contains("TEKMERION_MADD_STITCH")
            && tactic.contains("BRIDGE_POS")
            && tactic.contains("CONJ1")
            && tactic.contains("PROD_BOUND")
            && tactic.contains("EXIT_CARRY_S"),
        "the outer exit applies the in-answer library lemmas: {tactic}"
    );
    let answer =
        emit::inlined_answer(tactic, &repo()).expect("the madd answer inlines its lemma library");
    for lemma in [
        "let BRIDGE_POS = prove",
        "let CONJ1 = prove",
        "let EXIT_CARRY_S = prove",
        "let REINDEX = prove",
        "let DIAG_TRUNC = prove",
        "let SUM_RECOVER = prove",
        "let ACC_BOUND_3WORD = prove",
    ] {
        assert!(answer.contains(lemma), "the answer proves {lemma}");
    }
    let library = tekmerion::tools::arith_derive::madd_library_from_repo(&repo())
        .expect("the canonical scripts generate the in-answer library");
    assert!(
        !library.contains(".bench"),
        "the in-answer lemma library names no artifact path"
    );
}

/// T11.30.5: the in-answer library is generated from the committed canonical
/// scripts, block for block.  There is no Rust-side proof text to drift.
#[test]
fn the_inlined_library_is_generated_from_the_canonical_scripts() {
    use tekmerion::tools::arith_derive::{
        madd_library_from_repo, madd_library_from_sources, parse_blocks, MADD_CORE_SCRIPT,
        MADD_PRELUDE_SCRIPT, MADD_ROOTS,
    };
    let core =
        std::fs::read_to_string(repo().join(MADD_CORE_SCRIPT)).expect("the core script is tracked");
    let prelude = std::fs::read_to_string(repo().join(MADD_PRELUDE_SCRIPT))
        .expect("the prelude script is tracked");
    let generated = madd_library_from_sources(&[&core, &prelude])
        .expect("the canonical scripts generate the library");
    assert_eq!(
        generated,
        madd_library_from_repo(&repo()).expect("the repo generation agrees")
    );

    // Every selected block is byte-identical to its canonical script block and
    // every id is defined exactly once across the two scripts.
    let mut canonical = std::collections::BTreeMap::new();
    for source in [&core, &prelude] {
        for block in parse_blocks(source) {
            let previous = canonical.insert(block.id.clone(), block.text);
            assert!(previous.is_none(), "{} is defined twice", block.id);
        }
    }
    let selected: Vec<String> = parse_blocks(&generated)
        .into_iter()
        .map(|block| block.id)
        .collect();
    for root in MADD_ROOTS {
        assert!(
            selected.iter().any(|id| id == root),
            "the root {root} is selected"
        );
    }
    for id in &selected {
        let text = canonical
            .get(id)
            .unwrap_or_else(|| panic!("{id} is not canonical"));
        assert!(
            generated.contains(text.as_str()),
            "{id} is emitted verbatim"
        );
    }

    // Deterministic and artifact-free.
    assert_eq!(
        generated,
        madd_library_from_sources(&[&core, &prelude]).expect("generation is deterministic")
    );
    assert!(
        !generated.contains(".bench"),
        "the library names no artifact path"
    );
}

/// XCII.339/T11.66.9: the x86-state support library is the ARM library with
/// exactly the five state-binding lemmas stated over `x86state`, followed by
/// the general x86 overflow-channel and `bigdigit` bridge script.  The ARM
/// generation `madd_library_from_repo` returns is unchanged and stays the
/// default.
#[test]
fn the_x86_support_library_differs_only_in_the_state_binders() {
    use tekmerion::tools::arith_derive::{
        madd_library_from_repo, madd_library_from_repo_for_state, parse_blocks_with_definitions,
        MADD_BRIDGE_X86_SCRIPT, MADD_CORE_SCRIPT, MADD_PRELUDE_SCRIPT, MADD_PRELUDE_X86_SCRIPT,
    };
    let arm = madd_library_from_repo(&repo()).expect("the ARM library generates");
    assert_eq!(
        arm,
        madd_library_from_repo_for_state(&repo(), "armstate").expect("the ARM state selects ARM")
    );
    let x86 =
        madd_library_from_repo_for_state(&repo(), "x86state").expect("the x86 library generates");
    assert!(x86.contains("(s:x86state)"), "the x86 lemmas bind x86state");
    assert!(
        !x86.contains(":armstate"),
        "no armstate annotation survives in the x86 library"
    );
    let arm_with_binders = arm
        .replace("(s:armstate)", "(s:x86state)")
        .replace("(s':armstate)", "(s':x86state)");
    assert!(
        x86.starts_with(&arm_with_binders),
        "the x86 library begins with the ARM library with the state binders changed"
    );
    // T11.66.9: the x86 answer additionally carries the general `c4` channel
    // and the `bigdigit` -> `val` bridge.  The ARM answer does not, so its bytes
    // are unchanged.
    let bridge_src = std::fs::read_to_string(repo().join(MADD_BRIDGE_X86_SCRIPT))
        .expect("the x86 bridge script is tracked");
    let mut bridge = String::new();
    for block in parse_blocks_with_definitions(&bridge_src) {
        bridge.push_str(&block.text);
        bridge.push_str("\n\n");
    }
    assert_eq!(
        x86,
        format!("{}\n{}\n", arm_with_binders.trim_end(), bridge.trim_end()),
        "the x86 library is the ARM library plus the bridge script"
    );
    for lemma in [
        "let c4 = new_definition",
        "let C4_PREFIX_INDEX = prove",
        "let C4_OVERFLOW_ZERO_X86 = prove",
        "let BIGDIGIT_BYTES64_VAL = prove",
        "let MADD_BIGDIGIT_SUM_READ = prove",
    ] {
        assert!(x86.contains(lemma), "the x86 library carries {lemma}");
        assert!(
            !arm.contains(lemma),
            "the ARM library does not carry {lemma}"
        );
    }
    for script in [
        MADD_CORE_SCRIPT,
        MADD_PRELUDE_SCRIPT,
        MADD_PRELUDE_X86_SCRIPT,
        MADD_BRIDGE_X86_SCRIPT,
    ] {
        assert!(repo().join(script).is_file(), "{script} is tracked");
    }
    assert_ne!(MADD_PRELUDE_SCRIPT, MADD_PRELUDE_X86_SCRIPT);
}

/// Negative control: the contract must reject the over-broad literal that
/// inflated the `madd` obligations.
#[test]
fn a_deliberately_wrong_accumulate_literal_is_rejected() {
    let decoded = [3usize, 5, 6, 7];
    let over_broad: Vec<usize> = (1..=9).collect();
    let error = emit::check_accumulate_contract("madd", &over_broad, &decoded)
        .expect_err("the [1..9] literal must be refused against [3;5;6;7]");
    assert!(
        error.contains("emitted") && error.contains("decoded"),
        "the refusal must name both sets: {error}"
    );
    assert!(
        emit::check_accumulate_contract("madd", &[3, 5, 6, 7, 8], &decoded).is_err(),
        "an extra step must be refused"
    );
    assert!(
        emit::check_accumulate_contract("madd", &[7, 6, 5, 3], &decoded).is_ok(),
        "the comparison is over the set, not the order"
    );
}

/// T11.29.1: the rendered-text parser must fail closed on malformed syntax
/// instead of returning an empty/absent list.
#[test]
fn a_malformed_emitted_accumulate_call_is_refused() {
    // A well-formed call parses, including the simulation interval.
    let ok = emit::emitted_accumulate_calls("ARM_ACCSTEPS_TAC EXEC [3;5;6;7] (1--8)")
        .expect("well-formed call");
    assert_eq!(ok.len(), 1);
    assert_eq!(ok[0].interval, (1, 8));
    assert_eq!(ok[0].steps, vec![3, 5, 6, 7]);

    for malformed in [
        "ARM_ACCSTEPS_TAC EXEC [3;5;6;7",       // unterminated list
        "ARM_ACCSTEPS_TAC EXEC 3;5;6;7 (1--8)", // missing '['
        "ARM_ACCSTEPS_TAC EXEC [3;x;7] (1--8)", // non-numeric token
        "ARM_ACCSTEPS_TAC EXEC [3;5] ",         // missing interval
        "ARM_ACCSTEPS_TAC EXEC [3;5] (1--N)",   // symbolic interval
        "ARM_ACCSTEPS_TAC <exec> [3] (1--8)",   // unrecognised exec constant
    ] {
        assert!(
            emit::emitted_accumulate_calls(malformed).is_err(),
            "malformed call was accepted: {malformed:?}"
        );
        assert!(
            emit::emitted_accumulate_sets(malformed).is_err(),
            "malformed call was accepted by emitted_accumulate_sets: {malformed:?}"
        );
    }
}

/// XCII.364: the shared positional renderer is state-agnostic.  The x86 `madd`
/// refusal may report the derived relation, but that relation must be lowered
/// through the same `StateRoleMap` the emitted candidate uses: a decoded operand
/// (`qword ptr [r12]`) or a versioned carry (`r14@0`) is not a HOL term and must
/// never reach the reported invariant.  The ARM answer must stay byte-identical
/// (the XCII.300 golden), which pins the lowering as architecture-neutral.
#[test]
fn the_x86_madd_invariant_is_lowered_and_the_arm_answer_is_unchanged() {
    use tekmerion::tools::sha256;

    let root = repo();
    let object = root.join(".bench/s2n-bignum/x86/generic/bignum_madd.o");
    let arm_object = root.join(".bench/s2n-bignum/arm/generic/bignum_madd.o");
    if !object.is_file() || !arm_object.is_file() || !root.join(".bench/problems.json").is_file() {
        return; // hermetic when the benchmark tree is absent
    }
    let task = "x86.bignum_madd.BIGNUM_MADD_CORRECT";
    let out = std::env::temp_dir().join(format!(
        "tekmerion_xcii364_xmadd_{}.tactic",
        std::process::id()
    ));
    let _ = fs::remove_file(&out);
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_emit_x86"))
        .args(["--task", task, "--mode", "answer", "--out"])
        .arg(&out)
        .output()
        .expect("the emit_x86 binary runs");
    let combined = format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    // T11.66.3: the blanket x86 refusal is gone, so the normal route emits its
    // candidate instead of refusing.  The rendered relation must still be
    // lowered through the shared role map (no raw decoded spellings).
    assert!(
        output.status.success(),
        "the x86 madd route emits its candidate: {combined}"
    );
    let answer = fs::read_to_string(&out).expect("the emitted x86 candidate was written");
    let _ = fs::remove_file(&out);
    for raw in ["qword ptr [", "@0", "@1"] {
        assert!(
            !answer.contains(raw),
            "the emitted candidate still contains the raw decoded spelling {raw:?}"
        );
    }
    assert!(
        answer.contains("x86state"),
        "the answer names the x86 state"
    );
    assert!(
        answer.contains("X86_MK_CORE_EXEC_RULE"),
        "the x86 candidate uses the trimmed core exec rule"
    );
    // T11.72.3: the literal-word pass runs where the PADOWN initialisation goal
    // is created, so no `val (word 0)` literal survives into the obligation; the
    // two inline counter/clamp facts and the pointer-successor rewrite are
    // emitted at their creation sites.
    assert!(
        !answer.contains("val (word 0)"),
        "the literal-word pass leaves no `val (word 0)` in the candidate"
    );
    assert!(
        answer.contains("INNER_INIT_RBX") && answer.contains("INNER_INIT_WORD_ADD"),
        "the x86 initialisation close carries its two inline facts"
    );
    assert!(
        answer.contains("MADD_POINTER_SUCCESSOR"),
        "the pointer successor is consumed on the zero-trip postcondition"
    );
    assert!(
        answer.contains("val (read") || answer.contains("bignum_from_memory"),
        "the emitted candidate names the target state"
    );
    // The product operands are the source operands' mathematical digits
    // (XCII.364), not decoded spellings and not inline memory reads.
    assert!(
        answer.contains("bigdigit a (") && answer.contains("bigdigit b ("),
        "the x86 product reads its operand arrays as bigdigits"
    );
    // The schoolbook diagonal is complementary, never a_k * b_k.
    assert!(
        !answer.contains("(bigdigit a (((r101 - n) + k1))) * bigdigit a"),
        "the product is not a single operand squared"
    );
    // T11.66.3c: the invariant's operand pair is the decoded diagonal in the
    // reindexed binder, `a[(r + 1) - n + k] * b[r - ((r + 1) - n + k)]` (sum
    // `r`), not the store-offset-shifted `a[(r - n) + k]` (sum `r - 1`).  The
    // body uses the same pair at `i`.
    assert!(
        answer.contains("bigdigit a ((((r101 + 1) - n) + k1))")
            && answer.contains("bigdigit b (r101 - (((r101 + 1) - n) + k1))"),
        "the x86 invariant's operands are the decoded diagonal"
    );
    assert!(
        answer.contains("bigdigit a ((((i + 1) - n) + j))")
            && answer.contains("bigdigit b ((i - (((i + 1) - n) + j)))"),
        "the x86 inner body's operands are the decoded diagonal"
    );
    assert!(
        !answer.contains("((r101 - n) + k1)") && !answer.contains("((i - n) + j)"),
        "the store offset is not applied a second time to the loop-head binder"
    );
    // The overflow channel is constrained over the completed prefix.
    assert!(
        answer.contains("c4 t = 0"),
        "the inner summary carries the zero-overflow conjunct"
    );
    // T11.66.9: the x86 answer carries the defined overflow channel and the
    // general `bigdigit` -> `val` bridge, and cites both at the exit.
    for lemma in [
        "let c4 = new_definition",
        "let C4_PREFIX_INDEX = prove",
        "let C4_OVERFLOW_ZERO_X86 = prove",
        "let BIGDIGIT_BYTES64_VAL = prove",
        "let MADD_BIGDIGIT_SUM_READ = prove",
    ] {
        assert!(answer.contains(lemma), "the x86 answer inlines `{lemma}`");
    }
    assert!(
        answer.matches("C4_OVERFLOW_ZERO_X86").count() >= 2,
        "the exit cancels the c4 overflow sum with the proved lemma"
    );
    assert!(
        answer.matches("MADD_BIGDIGIT_SUM_READ").count() >= 2,
        "the exit bridges the bigdigit sum to the val reads"
    );
    // T11.72.3b: the zero-trip store conservation is closed by a register-only
    // store-frame instantiation derived from the decoded read-modify-write store.
    // The named general lemma (hyps=0, mask [1,2,3]) and the two carry lemmas it
    // consumes are inlined; no `@...@` template placeholder survives.
    for lemma in [
        "STORE_FRAME_CONSERVATION",
        "STORE_FRAME_CARRY",
        "STORE_FRAME_SHIFT_CARRY",
    ] {
        assert!(answer.contains(lemma), "the x86 answer inlines `{lemma}`");
    }
    assert!(
        answer.contains("register-only store-frame conservation"),
        "the x86 zero-trip close is the register-only store-frame instantiation"
    );
    assert!(
        !answer.contains("@ZP@") && !answer.contains("@PRE@") && !answer.contains("@GHOST@"),
        "the store-frame template is fully instantiated (no placeholder survives)"
    );
    // T11.66.3: the x86 candidate uses the statement's trimmed code span and the
    // decoded preamble length (the wrong-offset fixes).
    assert!(
        answer.contains("(word pc):int64,143"),
        "the trimmed code span is 0x8f"
    );
    assert!(
        answer.contains("(s7:x86state)"),
        "the head state is the decoded preamble end"
    );
    assert!(
        answer.contains("(1--7)"),
        "the preamble simulation is seven steps"
    );
    assert!(
        !answer.contains("(word pc):int64,146"),
        "the raw `max+4` span is gone"
    );

    // ARM byte-identity: the same shared lowering leaves the accepted answer
    // exactly as the XCII.300 receipt pins it.
    let arm_out = std::env::temp_dir().join(format!(
        "tekmerion_xcii364_amadd_{}.answer",
        std::process::id()
    ));
    let _ = fs::remove_file(&arm_out);
    let arm = std::process::Command::new(env!("CARGO_BIN_EXE_emit"))
        .args([
            "--task",
            "arm.bignum_madd.BIGNUM_MADD_CORRECT",
            "--mode",
            "answer",
            "--out",
        ])
        .arg(&arm_out)
        .output()
        .expect("the emit binary runs");
    assert!(
        arm.status.success(),
        "the ARM madd answer still emits: {}",
        String::from_utf8_lossy(&arm.stderr)
    );
    let answer = fs::read(&arm_out).expect("the ARM madd answer was written");
    let _ = fs::remove_file(&arm_out);
    // T11.66.3b: the terminal stitch now keeps its helper continuations inside
    // the second `THENL` arm (so a failed helper cannot replicate the chain) and
    // derives the exit state from the statement.  On ARM the derived state is
    // the same `s3`; only the regrouping changes the bytes.  The regrouped
    // answer was re-sealed on the ARM object: `CheckedVerdict`, conclusion
    // `de78735c…`, hyp=0, mask `[1,2,3]`, answer sha `3bee1769…`.
    assert_eq!(answer.len(), 123568, "the ARM madd answer length changed");
    assert_eq!(
        sha256::hex(&answer),
        "3bee1769f794691b25f6fe0892ae4bb8393406edfc7ec4e146bd98b47ae58d2f",
        "the ARM madd answer sha256 changed"
    );
}

/// T11.66.3e: the x86 emitted candidate must carry the *decoded* compare frame
/// and the ISA-neutral taken edge, not an ARM idiom.
///
/// The frame facts are generated from the decoded compare/branch pair (the
/// branch's read flags and the prologue's operand registers), the bound register
/// the guard reads is bound from the decoded preamble copy, and the zero-trip arm
/// resolves its taken edge through the flag model.  Nothing here is keyed to a
/// routine; the assertions are on the emitted text.
#[test]
fn the_x86_taken_edge_and_compare_frame_are_decoded() {
    let root = repo();
    let object = root.join(".bench/s2n-bignum/x86/generic/bignum_madd.o");
    if !object.is_file() || !root.join(".bench/problems.json").is_file() {
        return; // hermetic when the benchmark tree is absent
    }
    let out = std::env::temp_dir().join(format!(
        "tekmerion_xcii421_xmadd_{}.tactic",
        std::process::id()
    ));
    let _ = fs::remove_file(&out);
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_emit_x86"))
        .args([
            "--task",
            "x86.bignum_madd.BIGNUM_MADD_CORRECT",
            "--mode",
            "answer",
            "--out",
        ])
        .arg(&out)
        .output()
        .expect("the emit_x86 binary runs");
    assert!(
        output.status.success(),
        "the x86 madd route emits its candidate: {}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    let answer = fs::read_to_string(&out).expect("the emitted x86 candidate was written");
    let _ = fs::remove_file(&out);

    // The decoded bound copy (`mov rdx,rbp` in the preamble) is a generated
    // invariant fact; without it the guard's numeric face is underdetermined.
    assert!(
        answer.contains("read RBP s = word m"),
        "the invariant carries the decoded bound copy"
    );
    // The taken edge is emitted for the decoded `jbe` and discharged by the
    // taken numeric lemma, not by the ARM `b.ls` extent decision.
    assert!(
        answer.contains("INNER_JBE_TAKEN_WORD"),
        "the taken-edge numeric lemma is inlined"
    );
    // T11.66.7: the frame facts are derived from the decoded stream.  The counter
    // is `i + 1` at the inner head (the prologue `inc`), the destination pointer
    // is the decoded per-pass `add rsi,0x8`, and the overwritten `RDX` argument
    // is not an invariant.
    assert!(
        answer.contains("read R10 s = word (i + 1)"),
        "the inner counter carries the decoded prologue increment"
    );
    assert!(
        answer.contains("read RSI s = word_add (word z) (word (8 * i))"),
        "the destination pointer carries the decoded per-pass advance"
    );
    assert!(
        answer.contains("read RSI s = word_add (word z) (word (8 * k))"),
        "the outer destination pointer advances with the pass index"
    );
    assert!(
        !answer.contains("read RDX s = word m"),
        "an overwritten argument register is not an invariant"
    );
    assert!(
        answer.contains("taken-edge resolution for the decoded `jbe`"),
        "the zero-trip arm resolves the decoded taken edge"
    );
    assert!(
        answer.contains("INNER_JBE_TAKEN_TAIL"),
        "the taken edge derives the flag disjunction through the general tail lemma"
    );
    // The keeping stepper nominates the decoded flag reads and operands.
    assert!(
        answer.contains("`CF`; `ZF`]"),
        "the compare's read flags are nominated"
    );
    assert!(
        answer.contains("`RAX`; `RBP`; `RBX`"),
        "the compare's operand registers are nominated"
    );
}
