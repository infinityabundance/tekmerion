//! XCII.211 — the decoded operand pointers of the `madd` inner loop.
//!
//! XCII.210 showed that goal 0 (`madd` inner-body preservation) is unprovable
//! from the generated inner invariant: the body loads its operands through
//! `x14`/`x15` and the invariant never related those registers to the operand
//! arrays, so the loaded product could not be identified with the new summand
//! (T11.32.2, T11.34.4).
//!
//! This module pins the derivation the shared renderer now consumes:
//! [`derive_pointer_components`] reads the pointer setup (`lsl`/`add`/`sub`
//! between the outer head and the inner head) and the `ldr` address modes
//! (post-increment and counter index), and every identifier — pointer
//! register, array token, outer counter, `m`/`n` bound registers, inner
//! counter — comes from the decoded steps, the role map or the plan.  The
//! s2n-bignum reference invariant
//! (`.bench/s2n-bignum/arm/proofs/bignum_madd.ml:367-370`) carries the same
//! two facts; here they are a *confirmation* of the derived shape, not its
//! source — the mutation tests below move the decoded registers and the facts
//! follow.

use tekmerion::tools::arith_derive::{
    compose_body, compose_outer, derive_pointer_components, inner_operand_indices, sum_over_bound,
    Arch, ArrayRole, BodyComposition, KernelPlan, LoopBound, LoweringRefusal, OuterLoopContract,
    PointerOffset, PositionalRelation, RegisterRole, StateRoleMap, Summation,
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

/// The role map the emitter builds: the decoded arrays, the outer counter, the
/// bound registers and the two product-limb registers.
fn role_map() -> StateRoleMap {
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
    let steps = madd_slice();
    let (_, outer) = decoded_chain();
    let rel = PositionalRelation::from_outer(&outer).expect("the composed relation is positional");
    let words = rel.entry_words();
    let zero =
        !words.is_empty() && tekmerion::tools::arith_derive::entry_words_zeroed(&steps, &words);
    rel.with_zero_entry(zero).with_destination_name("z")
}

/// The binder the renderer chooses for the rule's progress variable.
fn progress_binder(invariant: &str) -> String {
    invariant
        .split("`\\")
        .nth(1)
        .and_then(|rest| rest.split(":num s.").next())
        .expect("the invariant has a typed progress binder")
        .to_string()
}

/// T11.32.2 / T11.34.4: the two operand pointers are read off the decoded
/// address expressions.  The post-incremented pointer starts at the diagonal
/// start (so its limb at remaining count `p` is `stop - p`), and the fixed
/// pointer is the outer counter less the decoded stop, with its load indexing
/// by the inner counter.
#[test]
fn the_pointer_components_are_derived_from_the_decoded_address_modes() {
    let steps = madd_slice();
    let plan = kernel();
    let roles = role_map();

    let components = derive_pointer_components(&steps, &plan, &roles, "x10")
        .expect("the decoded madd addresses determine the operand pointers");
    assert_eq!(components.len(), 2, "two operand loads: {components:?}");

    // The left pointer: the post-incremented register the `add x14, x14, x3`
    // setup produced, based on the array token holding the pointer `word x`.
    assert_eq!(components[0].register, "X14");
    assert_eq!(components[0].base, "x3");
    assert_eq!(components[0].offset, PointerOffset::StopMinusProgress);
    assert_eq!(components[0].adjust, 0);
    assert_eq!(
        components[0].load_index, None,
        "the left load is a post-increment, not a counter index"
    );
    // The right pointer: `sub x15, x9, x12`, based on `x5`, and the load adds
    // the decoded inner counter.
    assert_eq!(components[1].register, "X15");
    assert_eq!(components[1].base, "x5");
    assert_eq!(components[1].offset, PointerOffset::SuccessorMinusStop);
    assert_eq!(
        components[1].adjust, -1,
        "the offset is stated via the successor"
    );
    assert_eq!(components[1].load_index.as_deref(), Some("x10"));

    // The rendered invariant carries both facts in the state vocabulary, with
    // the rule's own progress binder.
    let text = relation()
        .inner_recursion_lowered(&plan, &roles.clone().with_pointers(components.clone()))
        .expect("the inner recursion lowers for the decoded madd");
    let binder = progress_binder(&text);
    assert!(
        text.contains(&format!(
            "read X14 s = word_add (word x) (word (8 * ((MIN (i + 1) m) - ({binder}))))"
        )),
        "the left pointer fact is the decoded array pointer advanced by the \
         diagonal stop less the remaining count:\n{text}"
    );
    assert!(
        text.contains(
            "read X15 s = word_add (word y) \
             (word (8 * (((i) + 1) - (MIN (i + 1) m)) + (2 EXP 64 - 8)))"
        ),
        "the right pointer fact is the decoded counter-less-stop offset:\n{text}"
    );
    // The load index is the counter the invariant already carries.
    assert!(
        text.contains(&format!("read X10 s = word {binder}")),
        "the indexed load's counter is carried by the invariant:\n{text}"
    );
    // Stable text: rendering twice is byte-identical.
    let again = relation()
        .inner_recursion_lowered(&plan, &roles.with_pointers(components))
        .expect("the inner recursion lowers again");
    assert_eq!(text, again, "the generated invariant is stable");
}

/// The facts are *derived*, not copied from the reference proof: renaming every
/// decoded pointer register moves the facts, and changing the decoded base
/// register moves the base.
#[test]
fn the_pointer_derivation_follows_the_decoded_registers() {
    let plan = kernel();
    let roles = role_map();

    // Rename the two address registers throughout the decoded slice.
    let mut renamed = madd_slice();
    for step in &mut renamed {
        for operand in &mut step.operands {
            *operand = operand.replace("x14", "x20").replace("x15", "x21");
        }
    }
    let components = derive_pointer_components(&renamed, &plan, &roles, "x10")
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
        "no reference register name survives the renaming:\n{text}"
    );

    // Move the left pointer's base from the `x` array to the `y` array: the
    // derived fact follows the decoded `add`.
    let mut moved = madd_slice();
    for step in &mut moved {
        if step.mnemonic == "add"
            && step.operands.len() == 3
            && step.operands[0] == "x14"
            && step.operands[2] == "x3"
        {
            step.operands[2] = "x5".to_string();
        }
    }
    let moved_components = derive_pointer_components(&moved, &plan, &roles, "x10")
        .expect("the moved base is still a decoded address expression");
    assert_eq!(moved_components[0].base, "x5");
    let moved_text = relation()
        .inner_recursion_lowered(&plan, &roles.with_pointers(moved_components))
        .expect("the moved pointer lowers");
    assert!(
        moved_text.contains("read X14 s = word_add (word y)"),
        "the fact uses the decoded base array, not a fixed one:\n{moved_text}"
    );
}

/// A setup or address mode outside the recognised shapes is refused, never
/// guessed: the refusal names what the decode did not establish.
#[test]
fn an_undecodable_pointer_setup_is_refused() {
    let plan = kernel();
    let roles = role_map();

    // `sub x15, x9, x12` replaced by a copy: the stop is lost.
    let mut no_stop = madd_slice();
    for step in &mut no_stop {
        if step.mnemonic == "sub" && step.operands.first().map(String::as_str) == Some("x15") {
            step.mnemonic = "mov".to_string();
            step.operands = vec!["x15".to_string(), "x9".to_string()];
        }
    }
    match derive_pointer_components(&no_stop, &plan, &roles, "x10") {
        Err(LoweringRefusal::UnderivablePointer { detail }) => {
            assert!(
                detail.contains("stop") || detail.contains("x15"),
                "the refusal names the lost decoded fact: {detail}"
            );
        }
        other => panic!("a lost stop must be refused, decoded {other:?}"),
    }

    // A post-increment that is not one limb: the stride is not decoded.
    let mut wrong_stride = madd_slice();
    for step in &mut wrong_stride {
        if step.mnemonic == "ldr" && step.operands.first().map(String::as_str) == Some("x11") {
            step.operands[2] = "#0x10".to_string();
        }
    }
    assert!(matches!(
        derive_pointer_components(&wrong_stride, &plan, &roles, "x10"),
        Err(LoweringRefusal::UnderivablePointer { .. })
    ));

    // An indexed load without the limb scale.
    let mut unscaled = madd_slice();
    for step in &mut unscaled {
        if step.mnemonic == "ldr" && step.operands.first().map(String::as_str) == Some("x12") {
            step.operands[1] = "[x15, x10]".to_string();
        }
    }
    assert!(matches!(
        derive_pointer_components(&unscaled, &plan, &roles, "x10"),
        Err(LoweringRefusal::UnderivablePointer { .. })
    ));

    // An index register that is not the decoded inner counter.
    let mut other_index = madd_slice();
    for step in &mut other_index {
        if step.mnemonic == "ldr" && step.operands.first().map(String::as_str) == Some("x12") {
            step.operands[1] = "[x15, x13, lsl #3]".to_string();
        }
    }
    assert!(matches!(
        derive_pointer_components(&other_index, &plan, &roles, "x10"),
        Err(LoweringRefusal::UnderivablePointer { .. })
    ));
}

/// Without decoded pointer components the renderer emits none: it never invents
/// a relation for a register the caller did not derive.
#[test]
fn no_pointer_fact_is_emitted_without_a_decoded_component() {
    let plan = kernel();
    let text = relation()
        .inner_recursion_lowered(&plan, &role_map())
        .expect("the inner recursion lowers without pointer components");
    assert!(text.contains("read X10 s = word"), "{text}");
    assert!(!text.contains("read X14 s"), "{text}");
    assert!(!text.contains("read X15 s"), "{text}");
}
