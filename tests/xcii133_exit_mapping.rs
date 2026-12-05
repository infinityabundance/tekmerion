//! T11.21.8: the x86 trimmed/entry/exit relationship.
//!
//! An x86 s2n-bignum statement names, in `read RIP s = word(pc + k)`, where
//! simulation stops. For a routine with a callee-saved prologue the proof
//! simulates the directive body and stops at the *first epilogue instruction*;
//! `X86_PROMOTE_RETURN_STACK_TAC` runs the trailing `pop`s and the `ret`
//! afterwards. So `k` is the epilogue entry, not the decoded `ret`.
//!
//! These tests pin the structural resolver against the decoded layouts. The
//! addresses and byte counts are the trimmed-code offsets read from the
//! committed objects; see `research/receipts/xcii133-x86-madd-decode.md` for the
//! `objdump` evidence. No `+ delta` is encoded: the epilogue length is derived
//! from the run of `pop`s between the stated exit and the `ret`.

use tekmerion::tools::derive::Step;
use tekmerion::tools::emit::shape;

fn step(address: i64, mnemonic: &str, operands: &[&str]) -> Step {
    Step {
        index: 0,
        mnemonic: mnemonic.to_string(),
        operands: operands.iter().map(|o| o.to_string()).collect(),
        raw: String::new(),
        address,
    }
}

/// Build the region slice entered at `entry` and the index of its first `ret`.
fn region_from(full: &[Step], entry: i64) -> (Vec<Step>, usize) {
    let region: Vec<Step> = full
        .iter()
        .filter(|s| s.address >= entry)
        .cloned()
        .collect();
    let ret_step = region
        .iter()
        .position(|s| matches!(s.mnemonic.as_str(), "ret" | "retq"))
        .expect("region has a ret");
    (region, ret_step)
}

/// `bignum_madd` (System V, callee-saved prologue/epilogue). Trimmed layout:
///
/// ```text
/// 0x0 push rbx   0x1 push rbp   0x2 push r12   0x4 push r13
/// 0x6 push r14   0x8 push r15   0xa mov rbp,rdx   <- entry (pc + 0xa)
/// ...
/// 0x81 mov rax,r13                 <- last simulated instruction
/// 0x84 pop r15   <- stated exit (pc + 0x84)
/// 0x86 pop r14   0x88 pop r13   0x8a pop r12
/// 0x8c pop rbp   0x8d pop rbx
/// 0x8e ret        <- decoded ret, 0xa bytes after the exit
/// ```
fn bignum_madd_layout() -> Vec<Step> {
    vec![
        step(0x0, "push", &["rbx"]),
        step(0x1, "push", &["rbp"]),
        step(0x2, "push", &["r12"]),
        step(0x4, "push", &["r13"]),
        step(0x6, "push", &["r14"]),
        step(0x8, "push", &["r15"]),
        step(0xa, "mov", &["rbp", "rdx"]),
        step(0x81, "mov", &["rax", "r13"]),
        step(0x84, "pop", &["r15"]),
        step(0x86, "pop", &["r14"]),
        step(0x88, "pop", &["r13"]),
        step(0x8a, "pop", &["r12"]),
        step(0x8c, "pop", &["rbp"]),
        step(0x8d, "pop", &["rbx"]),
        step(0x8e, "ret", &[]),
    ]
}

#[test]
fn madd_exit_names_the_epilogue_and_the_ret_is_ten_bytes_later() {
    let full = bignum_madd_layout();
    let (region, ret_step) = region_from(&full, 0xa);
    let mapping = shape::resolve_x86_exit(&full, &region, ret_step, 0x84)
        .expect("the madd exit is the epilogue entry");

    assert_eq!(mapping.stated, 0x84, "stated exit is pc + 0x84");
    assert_eq!(mapping.ret_address, 0x8e, "the decoded ret is at 0x8e");
    assert_eq!(mapping.epilogue_len(), 0xa, "six pops span 0xa bytes");
    assert_eq!(
        mapping.epilogue,
        vec![0x84, 0x86, 0x88, 0x8a, 0x8c, 0x8d, 0x8e],
        "the epilogue is the pop run ending at the ret"
    );
    // The stated relation, the trimmed constant, and the raw object:
    //   pc + 0x84  (exit)  + 0xa (epilogue) = pc + 0x8e  (ret)
    //   0x8e + 4  (ENDBR64 trimmed)         = 0x92        (raw object ret)
    assert_eq!(mapping.stated + mapping.epilogue_len(), mapping.ret_address);
    assert_eq!(mapping.ret_address + 4, 0x92, "raw object ret offset");
}

#[test]
fn the_madd_identity_would_fail_the_old_direct_comparison() {
    // The old check compared the ret (0x8e) to the stated exit (0x84) and
    // refused. The resolved mapping is what makes the two consistent.
    let full = bignum_madd_layout();
    let (region, ret_step) = region_from(&full, 0xa);
    assert_ne!(region[ret_step].address, 0x84);
    assert_eq!(region[ret_step].address, 0x8e);
}

#[test]
fn the_resolver_is_fail_closed_on_a_wrong_epilogue() {
    // A pop that restores a register the prologue never pushed must be
    // refused, not silently adjusted.
    let mut full = bignum_madd_layout();
    for s in full.iter_mut() {
        if s.address == 0x86 {
            s.operands = vec!["rax".to_string()]; // prologue never pushed rax
        }
    }
    let (region, ret_step) = region_from(&full, 0xa);
    let err = shape::resolve_x86_exit(&full, &region, ret_step, 0x84)
        .expect_err("a mismatched epilogue is refused");
    assert!(err.contains("restores"), "{err}");

    // A non-pop instruction between the exit and the ret is refused too.
    let mut full = bignum_madd_layout();
    for s in full.iter_mut() {
        if s.address == 0x8a {
            s.mnemonic = "add".to_string();
            s.operands = vec!["rsp".to_string(), "0x8".to_string()];
        }
    }
    let (region, ret_step) = region_from(&full, 0xa);
    let err = shape::resolve_x86_exit(&full, &region, ret_step, 0x84)
        .expect_err("a non-pop in the epilogue is refused");
    assert!(err.contains("not a pop"), "{err}");
}

#[test]
fn a_stated_exit_that_is_not_a_boundary_is_refused() {
    let full = bignum_madd_layout();
    let (region, ret_step) = region_from(&full, 0xa);
    let err = shape::resolve_x86_exit(&full, &region, ret_step, 0x85)
        .expect_err("0x85 is not an instruction boundary");
    assert!(err.contains("not an instruction boundary"), "{err}");
}

/// The four existing x86 anchors map correctly under the same resolver.
///
/// * `bignum_add` / `bignum_sub` are System V, return directly: exit == ret.
/// * `bignum_add` / `bignum_sub` Windows wrappers push `rdi`, `rsi` and pop them
///   in reverse (`rsi`, `rdi`): the stated exit is the first pop.
#[test]
fn the_four_x86_anchors_map_correctly() {
    // x86.bignum_add.BIGNUM_ADD_CORRECT: exit pc+0x5c is the ret.
    let add = vec![
        step(0x0, "xor", &["r10", "r10"]),
        step(0x5b, "test", &["rdi", "rdi"]),
        step(0x5c, "ret", &[]),
    ];
    let (region, ret_step) = region_from(&add, 0);
    let m = shape::resolve_x86_exit(&add, &region, ret_step, 0x5c).expect("add exit is the ret");
    assert_eq!((m.ret_address, m.epilogue_len()), (0x5c, 0), "x86 add");

    // x86.bignum_sub.BIGNUM_SUB_CORRECT: exit pc+0xa5 is the ret.
    let sub = vec![
        step(0x0, "xor", &["r10", "r10"]),
        step(0xa4, "neg", &["rax"]),
        step(0xa5, "ret", &[]),
    ];
    let (region, ret_step) = region_from(&sub, 0);
    let m = shape::resolve_x86_exit(&sub, &region, ret_step, 0xa5).expect("sub exit is the ret");
    assert_eq!((m.ret_address, m.epilogue_len()), (0xa5, 0), "x86 sub");

    // x86.bignum_add.BIGNUM_ADD_WINDOWS_CORRECT: entry pc+0x18, exit pc+0x74,
    // ret pc+0x76 after `pop rsi; pop rdi`.
    let add_windows = vec![
        step(0x0, "push", &["rdi"]),
        step(0x1, "push", &["rsi"]),
        step(0x18, "xor", &["r10", "r10"]),
        step(0x73, "test", &["rdi", "rdi"]),
        step(0x74, "pop", &["rsi"]),
        step(0x75, "pop", &["rdi"]),
        step(0x76, "ret", &[]),
    ];
    let (region, ret_step) = region_from(&add_windows, 0x18);
    let m = shape::resolve_x86_exit(&add_windows, &region, ret_step, 0x74)
        .expect("add windows exit is the epilogue entry");
    assert_eq!(
        (m.ret_address, m.epilogue_len()),
        (0x76, 2),
        "x86 add windows"
    );

    // x86.bignum_sub.BIGNUM_SUB_WINDOWS_CORRECT: entry pc+0x18, exit pc+0xbf,
    // ret pc+0xc1 after `pop rsi; pop rdi`.
    let sub_windows = vec![
        step(0x0, "push", &["rdi"]),
        step(0x1, "push", &["rsi"]),
        step(0x18, "xor", &["r10", "r10"]),
        step(0xbe, "neg", &["rax"]),
        step(0xbf, "pop", &["rsi"]),
        step(0xc0, "pop", &["rdi"]),
        step(0xc1, "ret", &[]),
    ];
    let (region, ret_step) = region_from(&sub_windows, 0x18);
    let m = shape::resolve_x86_exit(&sub_windows, &region, ret_step, 0xbf)
        .expect("sub windows exit is the epilogue entry");
    assert_eq!(
        (m.ret_address, m.epilogue_len()),
        (0xc1, 2),
        "x86 sub windows"
    );
}
