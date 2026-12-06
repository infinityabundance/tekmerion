//! T11.42.6 — the fail-open lint (`src/tools/fail_open.rs`).
//!
//! P1's failure in the `madd` carrier was hidden behind `TRY`, which a reviewer
//! counts as the seventh masked failure. These tests pin the lint and the madd
//! inventory:
//!
//! * `FAIL_TAC` and `with _ -> ()` are always violations;
//! * a bare `TRY` is a violation;
//! * a `TRY` inside a labelled premise is allowed and recorded;
//! * the real emitted `inner_padown_close` tactic is linted, the occurrence
//!   count is pinned, and every `TRY` is either allowed or listed as a
//!   violation (the count is not forced to zero);
//! * `|| true` is reported by the shell lint.
//!
//! The lint reports; it does not edit the emitter, and it must not fail the
//! build on the existing `TRY`s.

use tekmerion::tools::arith_derive::{
    compose_body, compose_outer, derive_pointer_components, inner_operand_indices, sum_over_bound,
    Arch, ArrayRole, BodyComposition, BodyDecomposition, KernelPlan, LoopBound, OuterLoopContract,
    PositionalRelation, RegisterRole, StateRoleMap, Summation,
};
use tekmerion::tools::derive::Step;
use tekmerion::tools::disasm::parse_disassembly;
use tekmerion::tools::emit::inner_padown_close;
use tekmerion::tools::fail_open::{lint_hol, lint_shell, FailOpenKind};

/// The real decoded ARM `bignum_madd` (s2n-bignum, `arm/generic/bignum_madd.S`).
fn madd_slice() -> Vec<Step> {
    let text = "\
0000000000000000 <bignum_madd>:\n\
   0: cbz x0, 0x90 <Lbignum_madd_end>\n\
   4: mov x6, xzr\n\
   8: mov x7, xzr\n\
   c: mov x9, xzr\n\
  10: ldr x8, [x1, x9, lsl #3]\n\
  14: adds x6, x6, x8\n\
  18: adcs x7, x7, xzr\n\
  1c: adc x8, xzr, xzr\n\
  20: add x11, x9, #0x1\n\
  24: cmp x11, x2\n\
  28: csel x12, x11, x2, lo\n\
  2c: subs x11, x11, x4\n\
  30: csel x11, x11, xzr, hs\n\
  34: subs x10, x12, x11\n\
  38: b.ls 0x74 <Lbignum_madd_innerend>\n\
  3c: lsl x14, x11, #3\n\
  40: add x14, x14, x3\n\
  44: sub x15, x9, x12\n\
  48: lsl x15, x15, #3\n\
  4c: add x15, x15, x5\n\
  50: ldr x11, [x14], #0x8\n\
  54: ldr x12, [x15, x10, lsl #3]\n\
  58: mul x13, x11, x12\n\
  5c: umulh x11, x11, x12\n\
  60: adds x6, x6, x13\n\
  64: adcs x7, x7, x11\n\
  68: adc x8, x8, xzr\n\
  6c: subs x10, x10, #0x1\n\
  70: b.ne 0x50 <Lbignum_madd_innerloop>\n\
  74: str x6, [x1, x9, lsl #3]\n\
  78: mov x6, x7\n\
  7c: mov x7, x8\n\
  80: add x9, x9, #0x1\n\
  84: cmp x9, x0\n\
  88: b.lo 0x10 <Lbignum_madd_outerloop>\n\
  8c: mov x0, x6\n\
  90: ret\n";
    parse_disassembly(text)
}

fn decoded_chain() -> (Summation, tekmerion::tools::arith_derive::OuterComposition) {
    let steps = madd_slice();
    let inner: Vec<Step> = steps
        .iter()
        .filter(|step| (0x50..0x6c).contains(&step.address))
        .cloned()
        .collect();
    let composed = match compose_body(Arch::Arm, &inner) {
        BodyComposition::Composed(composed) => composed,
        BodyComposition::Missing(missing) => panic!("the madd inner body must compose: {missing}"),
    };
    let bound = LoopBound::from_decoded(&steps, "arm", "x10", "N")
        .expect("the decoded inner counter bounds the inner loop");
    let summation = sum_over_bound(&composed.relation, &bound).expect("the inner recurrence sums");
    let contract = OuterLoopContract::from_decoded(&steps, "arm", "x9", "x10", "P", "N")
        .expect("the outer contract is decoded from the CFG");
    let outer = compose_outer(&summation, &contract).expect("the inner summary composes");
    (summation, outer)
}

fn kernel() -> KernelPlan {
    KernelPlan {
        exec: "BIGNUM_MADD_EXEC".to_string(),
        state: "s".to_string(),
        outer_index: "k".to_string(),
        body_index: "i".to_string(),
        outer_extent: "p".to_string(),
        outer_head: "pc + 0x10".to_string(),
        outer_test: "pc + 0x84".to_string(),
        inner_head: "pc + 0x50".to_string(),
        inner_test: "pc + 0x70".to_string(),
        result: "z".to_string(),
        operand_a: "a".to_string(),
        operand_b: "b".to_string(),
        operand_c: "c".to_string(),
        len_m: "m".to_string(),
        len_n: "n".to_string(),
        len_p: "p".to_string(),
    }
}

/// The runtime role map `emit.rs` builds for the `madd` inner invariant.
fn base_roles() -> StateRoleMap {
    let (_, outer) = decoded_chain();
    let (left, right) = inner_operand_indices(&outer.certificate.contract.index, "n")
        .expect("the decoded addresses determine the operand indices");
    StateRoleMap::new("s", "s0")
        .with_rename("P", "p")
        .with_array(
            "x1",
            ArrayRole::limb("x1", "word z")
                .with_count("p")
                .with_original("c"),
        )
        .with_array(
            "x3",
            ArrayRole::limb("x3", "word x")
                .with_count("m")
                .with_source_value("a"),
        )
        .with_array(
            "x5",
            ArrayRole::limb("x5", "word y")
                .with_count("n")
                .with_source_value("b"),
        )
        .with_register(
            "x9",
            RegisterRole::Counter {
                register: "X9".to_string(),
            },
        )
        .with_register(
            "x0",
            RegisterRole::Bound {
                register: "X0".to_string(),
                value: "word p".to_string(),
            },
        )
        .with_register(
            "x2",
            RegisterRole::Bound {
                register: "X2".to_string(),
                value: "word m".to_string(),
            },
        )
        .with_register(
            "x4",
            RegisterRole::Bound {
                register: "X4".to_string(),
                value: "word n".to_string(),
            },
        )
        .with_register(
            "x6",
            RegisterRole::Word {
                register: "X6".to_string(),
            },
        )
        .with_register(
            "x7",
            RegisterRole::Word {
                register: "X7".to_string(),
            },
        )
        .with_register(
            "x8",
            RegisterRole::Word {
                register: "X8".to_string(),
            },
        )
        .with_register(
            "x11",
            RegisterRole::Limb {
                register: "X11".to_string(),
                array: "x3".to_string(),
                index: Some(left),
            },
        )
        .with_register(
            "x12",
            RegisterRole::Limb {
                register: "X12".to_string(),
                array: "x5".to_string(),
                index: Some(right),
            },
        )
        .with_entry_ghost("x6", "l0")
        .with_entry_ghost("x7", "h0")
        .with_entry_ghost("x8", "c0")
}

fn wired_roles() -> StateRoleMap {
    let steps = madd_slice();
    let plan = kernel();
    let roles = base_roles();
    let components = derive_pointer_components(&steps, &plan, &roles, "X10")
        .expect("the decoded madd addresses determine the operand pointers");
    roles.with_pointers(components)
}

fn relation() -> PositionalRelation {
    let (_, outer) = decoded_chain();
    let rel = PositionalRelation::from_outer(&outer).expect("the composed relation is positional");
    let words = rel.entry_words();
    let zero = !words.is_empty()
        && tekmerion::tools::arith_derive::entry_words_zeroed(&madd_slice(), &words);
    rel.with_zero_entry(zero).with_destination_name("z")
}

/// The real decomposition of the decoded slice: the inner body is the eight
/// decoded steps `0x50..0x6c` (Vec indices 20..28) and the accumulated set is
/// the decoded `mul/adds/adcs/adc` (indices 22/24/25/26), rendered as `3;5;6;7`.
fn body_decomposition() -> BodyDecomposition {
    BodyDecomposition {
        prologue: (4, 20),
        inner: (20, 28),
        epilogue: (28, 34),
        accumulate: vec![22, 24, 25, 26],
    }
}

/// Render the emitted inner recovery for the real decoded slice.
fn padown_text() -> String {
    let steps = madd_slice();
    let plan = kernel();
    let roles = wired_roles();
    let (summation, outer) = decoded_chain();
    let inner = relation()
        .inner_recursion_lowered(&plan, &roles)
        .expect("the inner recursion lowers with the derived pointers");
    let body = body_decomposition();
    inner_padown_close(
        "BIGNUM_MADD_EXEC",
        &plan,
        &body,
        &inner,
        &steps,
        &roles,
        &outer,
        &summation,
    )
}

// 1. `FAIL_TAC` and a silent catch are always violations.
#[test]
fn fail_tac_and_silent_catch_are_always_violations() {
    let text = "foo THEN FAIL_TAC \"blocked\" THEN bar;\n\
                let _ = try f () with _ -> () in baz";
    let report = lint_hol(text);

    assert_eq!(
        report.occurrences.len(),
        2,
        "two fail-open sites: {report:#?}"
    );
    assert!(
        report.allowed.is_empty(),
        "`FAIL_TAC` and `with _ -> ()` are never allowed: {report:#?}"
    );
    assert_eq!(report.violations.len(), 2);
    assert!(report
        .violations
        .iter()
        .any(|site| site.kind == FailOpenKind::FailTac));
    assert!(report
        .violations
        .iter()
        .any(|site| site.kind == FailOpenKind::SilentCatch));
}

// 2. A bare `TRY` with no residual marker is a violation.
#[test]
fn a_bare_try_is_a_violation() {
    let report = lint_hol("foo THEN TRY (bar) THEN baz");

    assert_eq!(report.occurrences.len(), 1);
    assert_eq!(report.occurrences[0].kind, FailOpenKind::Try);
    assert!(
        report.allowed.is_empty(),
        "an unlabelled `TRY` must not be allowed: {report:#?}"
    );
    assert_eq!(report.violations.len(), 1);
}

// 3. A `TRY` inside a labelled premise is allowed and recorded, whether the
// marker is a leading comment or sits inside the guarded tactic.
#[test]
fn a_try_inside_a_labelled_premise_is_allowed_and_recorded() {
    let leading =
        "(* premise identity: region=inner-body rule=Preservation component=accumulator *) \
                   TRY (X_GEN_TAC `i':num` THEN STRIP_TAC)";
    let report = lint_hol(leading);
    assert_eq!(report.occurrences.len(), 1);
    assert_eq!(report.allowed.len(), 1, "the premise identity allows it");
    assert!(report.violations.is_empty(), "{report:#?}");
    assert_eq!(report.allowed[0].kind, FailOpenKind::Try);

    let inline = "TRY ((* carrier construction: discovered via D_T I = W*(pass) *) \
                  MATCH_MP_TAC NESTED_CONSERVATION)";
    let inline_report = lint_hol(inline);
    assert_eq!(inline_report.occurrences.len(), 1);
    assert_eq!(
        inline_report.allowed.len(),
        1,
        "the construction marker allows it: {inline_report:#?}"
    );
    assert!(inline_report.violations.is_empty());
}

// 4. The real emitted `madd` tactic is linted. The occurrence count is pinned;
// any `TRY` the lint cannot justify stays in `violations` and is listed as
// follow-up in `research/receipts/xcii219-lint-and-claim.md`, never silently
// removed.
#[test]
fn the_madd_emitted_tactic_is_linted_and_the_count_is_recorded() {
    let text = padown_text();
    let report = lint_hol(&text);

    eprintln!(
        "MADD_INVENTORY occurrences={} allowed={} violations={}",
        report.occurrences.len(),
        report.allowed.len(),
        report.violations.len()
    );
    for site in &report.violations {
        eprintln!(
            "MADD_VIOLATION line={} kind={:?} context={}",
            site.line, site.kind, site.context
        );
    }

    // The measured inventory on commit 587a6f3 (XCII.219), re-measured at
    // XCII.221: the keep-step accumulate helper adds one `TRY` (the accumulate
    // guard, matching `ARM_VACCSTEP_TAC`) and the body's memory-preservation
    // facts add one more (a safety net that leaves a memory-writing body at its
    // previous residual).  Both are recorded as follow-up in
    // `research/receipts/xcii221-reindex.md`.  These are pinned so a change to the
    // emitter that adds or removes a `TRY` must update the record.
    assert_eq!(
        report.occurrences.len(),
        21,
        "the madd tactic emits 21 `TRY` guards: {report:#?}"
    );
    assert_eq!(
        report.allowed.len(),
        8,
        "eight labelled premises are allowed"
    );
    assert_eq!(
        report.violations.len(),
        13,
        "thirteen `TRY` guards are not separately labelled"
    );

    // Every occurrence is classified exactly once, and every one is a `TRY`:
    // the emitter does not use `FAIL_TAC` or a silent catch.
    assert_eq!(
        report.allowed.len() + report.violations.len(),
        report.occurrences.len(),
        "every occurrence is either allowed or a violation"
    );
    assert!(
        report
            .occurrences
            .iter()
            .all(|site| site.kind == FailOpenKind::Try),
        "the madd tactic only emits `TRY`: {report:#?}"
    );

    // The lint surfaces the T11.42.6 defect: the accumulator attempt is an
    // unlabelled `TRY` nested inside the labelled body premise.
    assert!(
        report
            .violations
            .iter()
            .any(|site| site.context.contains("ACC_BOUND_3WORD")),
        "the unlabelled accumulator `TRY` must be reported: {report:#?}"
    );
}

// 5. A shell `|| true` is reported as a fail-open site.
#[test]
fn shell_or_true_is_reported() {
    let report = lint_shell("make check 2>/dev/null || true\necho done\n");

    assert_eq!(report.occurrences.len(), 1, "{report:#?}");
    assert_eq!(report.occurrences[0].kind, FailOpenKind::ShellOrTrue);
    assert!(report.allowed.is_empty(), "`|| true` is never allowed");
    assert_eq!(report.violations.len(), 1);
}
