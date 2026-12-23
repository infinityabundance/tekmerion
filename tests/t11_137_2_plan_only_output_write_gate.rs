//! T11.137.2/T11.118.20: generic plan-only output-word write gate.
//!
//! Native Rust only; no Python, no protected path access, no kernel run.

use tekmerion::tools::derive::Step;
use tekmerion::tools::emit::output_write_refusal_with;

fn step(index: usize, mnemonic: &str, operands: &[&str]) -> Step {
    Step::new(
        index,
        mnemonic,
        operands.iter().map(|operand| operand.to_string()).collect(),
    )
}

fn arm_query() -> &'static str {
    "`!z x a pc. nonoverlapping (word pc,0x20) (z,8 * 2) ==> ensures arm \
     (\\s. aligned_bytes_loaded s (word pc) routine_mc /\\ read PC s = word pc /\\ C_ARGUMENTS [z; x] s) \
     (\\s. read PC s = word (pc + 0x1c) /\\ bignum_from_memory (z,2) s = a) \
     (MAYCHANGE [PC] ,, MAYCHANGE [memory :> bytes(z,8 * 2)])`"
}

fn x86_query() -> &'static str {
    "`!z c x a pc. nonoverlapping (word pc,0x20) (z,8 * 2) ==> ensures x86 \
     (\\s. bytes_loaded s (word pc) (BUTLAST routine_tmc) /\\ read RIP s = word pc /\\ C_ARGUMENTS [z; c; x] s) \
     (\\s. read RIP s = word (pc + 0x1c) /\\ bignum_from_memory (z,2) s = a) \
     (MAYCHANGE [RIP] ,, MAYCHANGE [memory :> bytes(z,8 * 2)])`"
}

#[test]
fn missing_arm_output_word_is_refused() {
    let steps = vec![step(0, "str", &["x1", "[x0]"]), step(1, "ret", &[])];
    let refusal =
        output_write_refusal_with("arm", arm_query(), "z", 2, 64, &steps).expect("refusal");
    assert!(refusal.contains("output word(s) [1]"), "{refusal}");
    assert!(refusal.contains("result pointer `z`"), "{refusal}");
}

#[test]
fn complete_arm_output_with_pointer_copy_and_stp_is_accepted() {
    let copy = vec![
        step(0, "mov", &["x9", "x0"]),
        step(1, "str", &["x1", "[x9]"]),
        step(2, "str", &["x2", "[x9, #0x8]"]),
    ];
    assert!(output_write_refusal_with("arm", arm_query(), "z", 2, 64, &copy).is_none());

    let pair = vec![step(0, "stp", &["x1", "x2", "[x0]"])];
    assert!(output_write_refusal_with("arm", arm_query(), "z", 2, 64, &pair).is_none());

    let post_index = vec![
        step(0, "str", &["x1", "[x0]", "#0x8"]),
        step(1, "str", &["x2", "[x0]"]),
    ];
    assert!(output_write_refusal_with("arm", arm_query(), "z", 2, 64, &post_index).is_none());
}

#[test]
fn incomplete_arm_post_index_is_refused() {
    let steps = vec![step(0, "str", &["x1", "[x0]", "#0x8"])];
    let refusal =
        output_write_refusal_with("arm", arm_query(), "z", 2, 64, &steps).expect("refusal");
    assert!(refusal.contains("output word(s) [1]"), "{refusal}");
}

#[test]
fn x86_store_coverage_and_load_are_distinguished() {
    let complete = vec![
        step(0, "mov", &["QWORD PTR [rdi]", "rax"]),
        step(1, "mov", &["rax", "QWORD PTR [rdi]"]),
        step(2, "mov", &["QWORD PTR [rdi]", "rax"]),
        step(3, "mov", &["QWORD PTR [rdi+0x8]", "rax"]),
    ];
    assert!(output_write_refusal_with("x86", x86_query(), "z", 2, 64, &complete).is_none());

    let incomplete = vec![
        step(0, "mov", &["QWORD PTR [rdi]", "rax"]),
        step(1, "mov", &["rax", "QWORD PTR [rdi+0x8]"]),
    ];
    let refusal =
        output_write_refusal_with("x86", x86_query(), "z", 2, 64, &incomplete).expect("refusal");
    assert!(refusal.contains("output word(s) [1]"), "{refusal}");
}

#[test]
fn x86_pointer_copy_through_lea_is_tracked() {
    let steps = vec![
        step(0, "lea", &["r9", "[rdi+0x8]"]),
        step(1, "mov", &["QWORD PTR [rdi]", "rax"]),
        step(2, "mov", &["QWORD PTR [r9]", "rax"]),
    ];
    assert!(output_write_refusal_with("x86", x86_query(), "z", 2, 64, &steps).is_none());
}

#[test]
fn earlier_store_followed_by_load_is_not_a_final_write() {
    let steps = vec![
        step(0, "str", &["x1", "[x0]"]),
        step(1, "str", &["x1", "[x0, #0x8]"]),
        step(2, "ldr", &["x2", "[x0, #0x8]"]),
        step(3, "nop", &[]),
    ];
    let refusal =
        output_write_refusal_with("arm", arm_query(), "z", 2, 64, &steps).expect("refusal");
    assert!(refusal.contains("output word(s) [1]"), "{refusal}");
    assert!(refusal.contains("after their last store"), "{refusal}");
}

#[test]
fn unknown_indexed_addressing_is_refused() {
    let steps = vec![
        step(0, "str", &["x1", "[x0]"]),
        step(1, "str", &["x2", "[x0, x1, lsl #3]"]),
    ];
    let refusal = output_write_refusal_with("arm", arm_query(), "z", 2, 64, &steps)
        .expect("unresolvable indexed addressing must be refused");
    assert!(
        refusal.contains("addressing could not be resolved"),
        "{refusal}"
    );
    assert!(
        refusal.contains("refusing instead of failing open"),
        "{refusal}"
    );
}

#[test]
fn unresolvable_pointer_offset_is_refused() {
    let steps = vec![
        step(0, "mov", &["x9", "x0"]),
        step(1, "add", &["x9", "x9", "x1"]),
        step(2, "str", &["x1", "[x9]"]),
    ];
    let refusal = output_write_refusal_with("arm", arm_query(), "z", 2, 64, &steps)
        .expect("unresolvable pointer offset must be refused");
    assert!(
        refusal.contains("addressing could not be resolved"),
        "{refusal}"
    );
}

#[test]
fn missing_abi_mapping_or_non_word_span_is_refused() {
    let steps = vec![step(0, "str", &["x1", "[x0]"])];
    let no_abi = output_write_refusal_with("arm", "no C_ARGUMENTS list here", "z", 2, 64, &steps)
        .expect("missing ABI mapping is unresolved");
    assert!(no_abi.contains("C_ARGUMENTS"), "{no_abi}");
    let zero_digits = output_write_refusal_with("arm", arm_query(), "z", 0, 64, &steps)
        .expect("zero output span is unresolved");
    assert!(zero_digits.contains("cannot resolve"), "{zero_digits}");
    let non_word = output_write_refusal_with("arm", arm_query(), "z", 2, 63, &steps)
        .expect("non-word limb width is unresolved");
    assert!(non_word.contains("cannot resolve"), "{non_word}");
}

#[test]
fn resolved_arm_and_x86_routines_remain_accepted() {
    let arm_steps = vec![
        step(0, "str", &["x1", "[x0]"]),
        step(1, "str", &["x2", "[x0, #0x8]"]),
    ];
    assert!(output_write_refusal_with("arm", arm_query(), "z", 2, 64, &arm_steps).is_none());
    let x86_steps = vec![
        step(0, "mov", &["QWORD PTR [rdi]", "rax"]),
        step(1, "mov", &["QWORD PTR [rdi+0x8]", "rax"]),
    ];
    assert!(output_write_refusal_with("x86", x86_query(), "z", 2, 64, &x86_steps).is_none());
}
