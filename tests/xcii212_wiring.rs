//! XCII.212 — the emitter wiring for the derived operand pointers.
//!
//! XCII.211 added [`derive_pointer_components`], `StateRoleMap::with_pointers`
//! and the pointer conjunction in `inner_recursion_lowered`, but the runtime
//! role map built in `src/tools/emit.rs` never attached the components, so the
//! emitted inner invariant carried no `read X14`/`read X15` facts and goal 0
//! stayed unprovable from its own hypotheses (XCII.210).  XCII.212 wires the
//! derivation into the `madd` invariant assembly.
//!
//! These tests pin two things:
//!
//! * the wiring itself — `build_short` calls `derive_pointer_components` with
//!   the decoded `steps`, the `kernel` plan, the built `roles` and the phase
//!   counter, and records a refusal instead of inventing a fact;
//! * the *derived* origin — the wiring names no register, array or routine
//!   literal, and renaming the decoded pointer registers moves the rendered
//!   facts (so the facts cannot be copied from the reference proof).

use tekmerion::tools::arith_derive::{
    compose_body, compose_outer, derive_pointer_components, inner_operand_indices, sum_over_bound,
    Arch, ArrayRole, BodyComposition, KernelPlan, LoopBound, LoweringRefusal, OuterLoopContract,
    PositionalRelation, RegisterRole, StateRoleMap, Summation,
};
use tekmerion::tools::derive::Step;
use tekmerion::tools::disasm::parse_disassembly;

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

/// The role map `emit.rs` builds for the `madd` inner invariant: decoded
/// arrays, the outer counter, the `m`/`n`/`p` bounded registers, the two
/// product-limb registers and the entry ghosts.
fn runtime_roles() -> StateRoleMap {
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

fn relation() -> PositionalRelation {
    let (_, outer) = decoded_chain();
    let rel = PositionalRelation::from_outer(&outer).expect("the composed relation is positional");
    let words = rel.entry_words();
    let zero = !words.is_empty()
        && tekmerion::tools::arith_derive::entry_words_zeroed(&madd_slice(), &words);
    rel.with_zero_entry(zero).with_destination_name("z")
}

/// The wiring block, isolated: from the XCII.212 marker to the following
/// `prologue` declaration in `build_short`.
fn wiring_block() -> &'static str {
    let source = include_str!("../src/tools/emit.rs");
    let start = source
        .find("// XCII.212: attach the inner")
        .expect("emit.rs carries the XCII.212 pointer wiring");
    let rest = &source[start..];
    let end = rest
        .find("let prologue =")
        .expect("the wiring block precedes the body decomposition");
    &rest[..end]
}

/// The wiring is the specified one: it derives from the decoded `steps`, the
/// `kernel` plan, the built `roles` and the phase counter, attaches the result
/// with `with_pointers`, and records a refusal instead of inventing a fact.
#[test]
fn the_emitter_derives_and_attaches_the_pointer_components() {
    let block = wiring_block();

    assert!(
        block.contains("arith_derive::derive_pointer_components("),
        "the emitter does not call the pointer derivation:\n{block}"
    );
    for argument in ["&steps", "&kernel", "&roles", "&phase.counter"] {
        assert!(
            block.contains(argument),
            "the wiring does not pass `{argument}`:\n{block}"
        );
    }
    assert!(
        block.contains("roles.with_pointers(pointers)"),
        "the derived components are not attached to the role map:\n{block}"
    );
    assert!(
        block.contains("ROUTE_REASON reason=pointer-derivation-refused"),
        "a refusal is not recorded:\n{block}"
    );
    assert!(
        block.contains("Err(refusal) => println!"),
        "the refusal arm must only record, never build a fact:\n{block}"
    );
    // Derived, not literal: the wiring block spells no register or array token.
    for literal in ["x14", "x15", "x3", "x5", "x10", "X14", "X15", "X10"] {
        assert!(
            !block.contains(&format!("\"{literal}\"")),
            "the wiring block hard-codes `{literal}`:\n{block}"
        );
    }
}

/// The exact runtime shape lowers the derived facts: `phase.counter` reaches
/// the derivation in the plan's case (`X10`), the two components are the
/// decoded load bases, and attaching them puts both facts into the invariant
/// the emitter renders.
#[test]
fn the_wired_components_lower_into_the_runtime_invariant() {
    let steps = madd_slice();
    let plan = kernel();
    let roles = runtime_roles();

    // `emit.rs` passes the phase counter token, which the plan spells `X10`;
    // the derivation normalises it, so this is the real wiring argument.
    let components = derive_pointer_components(&steps, &plan, &roles, "X10")
        .expect("the decoded madd addresses determine the operand pointers");
    assert_eq!(components.len(), 2, "one component per product operand");
    assert_eq!(components[0].register, "X14");
    assert_eq!(components[1].register, "X15");

    let invariant = relation()
        .inner_recursion_lowered(&plan, &roles.clone().with_pointers(components))
        .expect("the inner recursion lowers for the decoded madd");
    assert!(
        invariant.contains("read X14 s = word_add (word x)"),
        "the wired left pointer fact is missing:\n{invariant}"
    );
    assert!(
        invariant.contains("read X15 s = word_add (word y)"),
        "the wired right pointer fact is missing:\n{invariant}"
    );
    assert!(
        invariant.contains("(2 EXP 64 - 8)"),
        "the right pointer is not stated in the word-safe successor form:\n{invariant}"
    );
}

/// The facts follow the decoded registers, not literals: renaming every
/// `x14`/`x15` in the decoded slice moves the rendered facts, and an
/// undecodable index is refused with no fact emitted.
#[test]
fn the_wired_facts_follow_the_decoded_registers() {
    let plan = kernel();
    let roles = runtime_roles();

    let mut renamed = madd_slice();
    for step in &mut renamed {
        for operand in &mut step.operands {
            *operand = operand.replace("x14", "x20").replace("x15", "x21");
        }
    }
    let components = derive_pointer_components(&renamed, &plan, &roles, "X10")
        .expect("renaming a register preserves the decoded address expression");
    assert_eq!(components[0].register, "X20");
    assert_eq!(components[1].register, "X21");
    let text = relation()
        .inner_recursion_lowered(&plan, &roles.clone().with_pointers(components))
        .expect("the renamed pointers lower");
    assert!(text.contains("read X20 s = word_add (word x)"), "{text}");
    assert!(text.contains("read X21 s = word_add (word y)"), "{text}");
    assert!(
        !text.contains("read X14 s") && !text.contains("read X15 s"),
        "no literal register name survives the renaming:\n{text}"
    );

    // An indexed load whose index is not the decoded inner counter is refused;
    // the refusal path leaves the roles unchanged, so no fact is emitted.
    let mut other_index = madd_slice();
    for step in &mut other_index {
        if step.mnemonic == "ldr" && step.operands.first().map(String::as_str) == Some("x12") {
            step.operands[1] = "[x15, x13, lsl #3]".to_string();
        }
    }
    match derive_pointer_components(&other_index, &plan, &roles, "X10") {
        Err(LoweringRefusal::UnderivablePointer { detail }) => {
            assert!(
                detail.contains("x10") || detail.contains("index"),
                "the refusal names the undecoded index: {detail}"
            );
        }
        other => panic!("an undecoded load index must be refused, got {other:?}"),
    }
    let unchanged = relation()
        .inner_recursion_lowered(&plan, &roles)
        .expect("the inner recursion lowers without pointer components");
    assert!(
        !unchanged.contains("read X14 s") && !unchanged.contains("read X15 s"),
        "the refusal path must not invent a pointer fact:\n{unchanged}"
    );
}
