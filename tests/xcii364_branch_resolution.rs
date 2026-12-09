//! T11.63.5 — the generic branch-resolution obligation.
//!
//! These pin the four outcomes the obligation must distinguish — taken,
//! not-taken, unresolved (a typed split) and refused — and the x86 emitter's
//! rendered obligation for the decoded clamp-and-skip `jbe`.  The predicate is
//! decoded from the authoritative flag model ([`ConditionCode`] +
//! [`x86_flag_model`]), not from a routine name.

use tekmerion::tools::arith_derive::{
    resolve_branch, BranchCertificate, BranchEdge, BranchRefusal, BranchResolution, ConditionCode,
    FlagId,
};
use tekmerion::tools::derive::Step;
use tekmerion::tools::emit::{
    decoded_padown_idiom, decoded_padown_idiom_x86, decoded_padown_x86_branch,
    x86_padown_branch_resolution, X86_PADOWN_BRANCH_HELPERS,
};

fn step(index: usize, address: i64, mnemonic: &str, operands: &[&str]) -> Step {
    Step {
        index,
        mnemonic: mnemonic.to_string(),
        operands: operands.iter().map(|s| s.to_string()).collect(),
        raw: String::new(),
        address,
    }
}

/// The x86 inner-head window of `bignum_madd`: `... cmovb ... cmovb ... sub; jbe`.
fn x86_clamp_slice() -> Vec<Step> {
    vec![
        step(0, 0x1e, "xor", &["r15", "r15"]),
        step(1, 0x21, "inc", &["r10"]),
        step(2, 0x24, "mov", &["rax", "r10"]),
        step(3, 0x27, "sub", &["rax", "r8"]),
        step(4, 0x2a, "cmovb", &["rax", "r15"]),
        step(5, 0x2e, "mov", &["rbx", "rbp"]),
        step(6, 0x31, "cmp", &["rbx", "r10"]),
        step(7, 0x34, "cmovb", &["rbx", "r10"]),
        step(8, 0x38, "mov", &["rdx", "r10"]),
        step(9, 0x3b, "sub", &["rdx", "rbx"]),
        step(10, 0x3e, "sub", &["rbx", "rax"]),
        step(11, 0x41, "jbe", &["0x6b"]),
        step(12, 0x43, "lea", &["r12", "rcx"]),
        step(13, 0x47, "lea", &["r11", "r9"]),
        step(14, 0x4b, "mov", &["rax", "r11"]),
    ]
}

fn x86_body() -> tekmerion::tools::arith_derive::BodyDecomposition {
    tekmerion::tools::arith_derive::BodyDecomposition {
        prologue: (1, 14),
        inner: (15, 19),
        epilogue: (20, 22),
        accumulate: vec![],
    }
}

fn compare_branch() -> (Step, Step) {
    (
        step(0, 0x3e, "sub", &["rbx", "rax"]),
        step(1, 0x41, "jbe", &["0x6b"]),
    )
}

#[test]
fn taken_edge_continues_on_the_certified_predicate() {
    let (compare, branch) = compare_branch();
    let cert = BranchCertificate {
        edge: BranchEdge::Taken,
        numeric: "val lower <= val upper".into(),
        premise: "MIN (i + 1) m - ((i + 1) - n) = 0".into(),
    };
    let resolution = resolve_branch(&compare, &branch, "s11", Some(&cert)).expect("resolved");
    assert_eq!(
        resolution.assumption().as_deref(),
        Some("(read CF s11 \\/ read ZF s11)")
    );
    assert!(matches!(
        resolution,
        BranchResolution::Resolved {
            edge: BranchEdge::Taken,
            ..
        }
    ));
}

#[test]
fn not_taken_edge_continues_on_the_complement() {
    let (compare, branch) = compare_branch();
    let cert = BranchCertificate {
        edge: BranchEdge::NotTaken,
        numeric: "val lower > val upper".into(),
        premise: "~(MIN (i + 1) m - ((i + 1) - n) = 0)".into(),
    };
    let resolution = resolve_branch(&compare, &branch, "s11", Some(&cert)).expect("resolved");
    assert_eq!(
        resolution.assumption().as_deref(),
        Some("~(read CF s11 \\/ read ZF s11)")
    );
}

#[test]
fn without_a_certificate_the_branch_splits_into_two_paths() {
    let (compare, branch) = compare_branch();
    let resolution = resolve_branch(&compare, &branch, "s11", None).expect("split");
    match resolution {
        BranchResolution::Split {
            subject,
            taken,
            not_taken,
        } => {
            assert_eq!(subject.condition, ConditionCode::BelowOrEqual);
            assert_eq!(subject.condition.reads(), &[FlagId::Cf, FlagId::Zf]);
            assert_eq!(taken, "(read CF s11 \\/ read ZF s11)");
            assert_eq!(not_taken, "(~read CF s11 /\\ ~read ZF s11)");
        }
        other => panic!("expected a split, got {other:?}"),
    }
}

#[test]
fn a_compare_that_does_not_produce_the_flag_is_refused() {
    let (compare, branch) = (step(0, 0x1, "inc", &["rbx"]), step(1, 0x2, "jb", &["0x6b"]));
    assert!(matches!(
        resolve_branch(&compare, &branch, "s11", None),
        Err(BranchRefusal::FlagsNotProduced { .. })
    ));
}

#[test]
fn an_undefined_comparison_is_refused() {
    let (compare, branch) = (
        step(0, 0x1, "mul", &["rcx"]),
        step(1, 0x2, "jbe", &["0x6b"]),
    );
    assert!(matches!(
        resolve_branch(&compare, &branch, "s11", None),
        Err(BranchRefusal::UndefinedComparison { .. })
    ));
}

#[test]
fn a_non_conditional_branch_is_refused() {
    let (compare, branch) = (
        step(0, 0x1, "sub", &["rbx", "rax"]),
        step(1, 0x2, "jmp", &["0x6b"]),
    );
    assert_eq!(
        resolve_branch(&compare, &branch, "s11", None),
        Err(BranchRefusal::NotConditional {
            mnemonic: "jmp".into()
        })
    );
}

#[test]
fn the_x86_clamp_branch_is_recognised_and_the_arm_predicate_is_not_used() {
    let steps = x86_clamp_slice();
    let body = x86_body();
    assert_eq!(decoded_padown_x86_branch(&steps, &body), Some(11));
    assert!(decoded_padown_idiom_x86(&steps, &body));
    // The ARM gate requires `b.ls`; the x86 slice must not satisfy it.
    assert!(!decoded_padown_idiom(&steps, &body));
}

#[test]
fn the_x86_emitter_renders_the_flag_assertion() {
    let (compare, branch) = compare_branch();
    let lower = "(if val ((word_add (word i) (word 1)):int64) < m then \
                 ((word_add (word i) (word 1)):int64) else (word m):int64)";
    let upper = "(if val ((word_add (word i) (word 1)):int64) < n then (word 0):int64 else \
                 word_sub ((word_add (word i) (word 1)):int64) ((word n):int64))";
    let text = x86_padown_branch_resolution(&compare, &branch, "s11", lower, upper, "i", "p")
        .expect("the decoded jbe resolves");
    assert!(text.contains("SUBGOAL_THEN"));
    assert!(text.contains("~(read CF s11 \\/ read ZF s11)"));
    assert!(text.contains("INNER_JBE_WORD"));
    assert!(X86_PADOWN_BRANCH_HELPERS.contains("INNER_JBE_WORD"));
    assert!(X86_PADOWN_BRANCH_HELPERS.contains("VAL_WORD_SUB_CASES"));
}

#[test]
fn the_emitter_refuses_a_branch_whose_flag_is_not_produced() {
    let compare = step(0, 0x1, "inc", &["rbx"]);
    let branch = step(1, 0x2, "jb", &["0x6b"]);
    let err =
        x86_padown_branch_resolution(&compare, &branch, "s11", "(word 0)", "(word 1)", "i", "p")
            .expect_err("inc does not write CF");
    assert!(err.contains("branch obligation refuses"), "{err}");
}
