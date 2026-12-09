//! T11.63.5 / T11.65.7 — the generic branch-resolution obligation.
//!
//! These pin the outcomes the obligation must distinguish — taken, not-taken,
//! unresolved (a typed split) and refused — and the x86 emitter's rendered
//! obligation for the decoded clamp-and-skip `jbe`.  The predicate is decoded
//! from the authoritative flag model ([`ConditionCode`] + [`x86_flag_model`]),
//! not from a routine name.  T11.65.7 splits the input proposal
//! (`BranchCandidate`) from the bound result (`CheckedBranch`): a candidate
//! alone is not enough, and `cmp rax, rax; jne` taken is refused at the Rust
//! level.

use tekmerion::tools::arith_derive::{
    resolve_branch, BranchCandidate, BranchEdge, BranchEvidence, BranchRefusal, BranchResolution,
    BranchSite, CheckedBranch, ConditionCode, FlagId,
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

fn site() -> BranchSite<'static> {
    BranchSite {
        executable: "bignum_madd",
        state: "s11",
    }
}

fn evidence(numeric: &str) -> BranchEvidence {
    BranchEvidence::new("INNER_JBE_WORD", numeric)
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
        step(10, 0x3e, "sub", &["rbx", "rax"]),
        step(11, 0x41, "jbe", &["0x6b"]),
    )
}

#[test]
fn taken_edge_continues_on_the_certified_predicate() {
    let (compare, branch) = compare_branch();
    let candidate = BranchCandidate {
        edge: BranchEdge::Taken,
        numeric: "val lower <= val upper".into(),
        premise: "MIN (i + 1) m - ((i + 1) - n) = 0".into(),
    };
    let resolution = resolve_branch(
        &compare,
        &branch,
        &site(),
        Some(&candidate),
        Some(&evidence("val lower <= val upper")),
    )
    .expect("resolved");
    assert_eq!(
        resolution.assumption().as_deref(),
        Some("(read CF s11 \\/ read ZF s11)")
    );
    assert!(matches!(
        resolution,
        BranchResolution::Resolved(ref checked) if checked.edge == BranchEdge::Taken
    ));
}

#[test]
fn not_taken_edge_continues_on_the_complement() {
    let (compare, branch) = compare_branch();
    let candidate = BranchCandidate {
        edge: BranchEdge::NotTaken,
        numeric: "val lower > val upper".into(),
        premise: "~(MIN (i + 1) m - ((i + 1) - n) = 0)".into(),
    };
    let resolution = resolve_branch(
        &compare,
        &branch,
        &site(),
        Some(&candidate),
        Some(&evidence("val lower > val upper")),
    )
    .expect("resolved");
    assert_eq!(
        resolution.assumption().as_deref(),
        Some("~(read CF s11 \\/ read ZF s11)")
    );
}

#[test]
fn a_checked_branch_binds_the_executable_and_addresses() {
    let (compare, branch) = compare_branch();
    let candidate = BranchCandidate {
        edge: BranchEdge::NotTaken,
        numeric: "val lower > val upper".into(),
        premise: "the inner pass has positive extent".into(),
    };
    let checked: CheckedBranch = match resolve_branch(
        &compare,
        &branch,
        &site(),
        Some(&candidate),
        Some(&evidence("val lower > val upper")),
    )
    .expect("resolved")
    {
        BranchResolution::Resolved(checked) => checked,
        other => panic!("expected a checked branch, got {other:?}"),
    };
    assert_eq!(checked.executable, "bignum_madd");
    assert_eq!(checked.compare_index, 10);
    assert_eq!(checked.compare_address, 0x3e);
    assert_eq!(checked.branch_index, 11);
    assert_eq!(checked.branch_address, 0x41);
    assert_eq!(checked.state, "s11");
    assert_eq!(checked.predicate, "val lower > val upper");
    assert_eq!(checked.edge, BranchEdge::NotTaken);
    assert_eq!(checked.theorem, "INNER_JBE_WORD");
    assert_eq!(checked.flag_definitions.len(), 2);
    assert!(checked
        .flag_definitions
        .iter()
        .all(|definition| definition.producer_address == 0x3e && definition.producer_index == 10));
}

#[test]
fn without_a_candidate_the_branch_splits_into_two_paths() {
    let (compare, branch) = compare_branch();
    let resolution = resolve_branch(&compare, &branch, &site(), None, None).expect("split");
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
fn a_candidate_without_evidence_is_refused() {
    let (compare, branch) = compare_branch();
    let candidate = BranchCandidate {
        edge: BranchEdge::NotTaken,
        numeric: "val lower > val upper".into(),
        premise: "the inner pass has positive extent".into(),
    };
    assert_eq!(
        resolve_branch(&compare, &branch, &site(), Some(&candidate), None),
        Err(BranchRefusal::MissingEvidence {
            edge: BranchEdge::NotTaken
        })
    );
}

#[test]
fn a_self_compare_cannot_take_the_inequality_edge() {
    // `cmp rax, rax` sets ZF, so `jne` cannot be taken.  The Rust resolver must
    // refuse the taken candidate by name, not merely rely on the HOL tactic.
    let compare = step(2, 0x10, "cmp", &["rax", "rax"]);
    let branch = step(3, 0x13, "jne", &["0x6b"]);
    let candidate = BranchCandidate {
        edge: BranchEdge::Taken,
        numeric: "val rax <> val rax".into(),
        premise: "true".into(),
    };
    match resolve_branch(
        &compare,
        &branch,
        &site(),
        Some(&candidate),
        Some(&evidence("val rax <> val rax")),
    ) {
        Err(BranchRefusal::UnreachableEdge {
            branch,
            compare,
            edge,
            taken_truth,
            ..
        }) => {
            assert_eq!(branch, "jne");
            assert_eq!(compare, "cmp");
            assert_eq!(edge, BranchEdge::Taken);
            assert!(!taken_truth);
        }
        other => panic!("expected an unreachable-edge refusal, got {other:?}"),
    }
}

#[test]
fn a_compare_that_does_not_produce_the_flag_is_refused() {
    let (compare, branch) = (step(0, 0x1, "inc", &["rbx"]), step(1, 0x2, "jb", &["0x6b"]));
    assert!(matches!(
        resolve_branch(&compare, &branch, &site(), None, None),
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
        resolve_branch(&compare, &branch, &site(), None, None),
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
        resolve_branch(&compare, &branch, &site(), None, None),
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
    let text = x86_padown_branch_resolution(
        "bignum_madd_x86",
        &compare,
        &branch,
        "s11",
        lower,
        upper,
        "i",
        "p",
    )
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
    let err = x86_padown_branch_resolution(
        "bignum_madd_x86",
        &compare,
        &branch,
        "s11",
        "(word 0)",
        "(word 1)",
        "i",
        "p",
    )
    .expect_err("inc does not write CF");
    assert!(err.contains("branch obligation refuses"), "{err}");
}
