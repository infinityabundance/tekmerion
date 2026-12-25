//! T11.138 step 6 — private x86 decode fixtures for the arithmetic forms the
//! forward-Montgomery/const-mul-mod equations depend on: `mulx` + `adcx`/`adox`,
//! `shld`, and an `sbb r,r` carry mask.
//!
//! The fixtures live under `research/dev-corpus/private-x86-t11_138/` and are
//! synthetic development routines (no benchmark, reserve or protected target).
//! These tests exercise the shared decoders and the missing-equation refusal.

use tekmerion::tools::derive::{self, Step};
use tekmerion::tools::disasm::{parse_disassembly, trim_x86_prefix};
use tekmerion::tools::emit::{
    check_forward_mont_equations, decoded_accumulate_set, forward_mont_equation_mnemonics, shape,
    x86_forward_mont_accumulate,
};

const MULX_DIS: &str =
    include_str!("../research/dev-corpus/private-x86-t11_138/mulx_adcx_adox.dis");
const SHLD_DIS: &str = include_str!("../research/dev-corpus/private-x86-t11_138/shld_fold.dis");
const SBB_DIS: &str = include_str!("../research/dev-corpus/private-x86-t11_138/sbb_rr_mask.dis");

fn trimmed(text: &str, name: &str) -> Vec<Step> {
    trim_x86_prefix(parse_disassembly(text), name).expect("trimmed x86 fixture")
}

#[test]
fn private_mulx_adcx_adox_fixture_decodes_and_requires_equations() {
    let steps = trimmed(MULX_DIS, "mulx_adcx_adox");
    let mulx: Vec<&Step> = steps.iter().filter(|s| s.mnemonic == "mulx").collect();
    assert_eq!(mulx.len(), 1, "fixture carries one mulx product");
    assert_eq!(mulx[0].operands, vec!["r9", "r8", "rcx"]);
    assert_eq!(steps.iter().filter(|s| s.mnemonic == "adcx").count(), 1);
    assert_eq!(steps.iter().filter(|s| s.mnemonic == "adox").count(), 1);

    // Shape recogniser: the decoded dual-carry product slice is recognised.
    let plan =
        shape::classify_mulx_dual_carry(&steps).expect("mulx dual-carry fixture is recognised");
    assert_eq!(plan.mulx.len(), 1);
    assert_eq!(plan.adcx.len(), 1);
    assert_eq!(plan.adox.len(), 1);

    // The structural accumulate builder includes nil-coverage products/carries.
    let last = steps.len();
    let derived = decoded_accumulate_set("x86", &steps);
    let accumulate = x86_forward_mont_accumulate(&steps, &derived, last);
    assert!(
        accumulate.contains(&mulx[0].index),
        "mulx is in the accumulate set"
    );
    check_forward_mont_equations("x86", &steps, &accumulate, last)
        .expect("full accumulate set has no missing equation");

    // Removing the mulx step must be refused by name before any kernel run.
    let without_mulx: Vec<usize> = accumulate
        .iter()
        .copied()
        .filter(|&n| n != mulx[0].index)
        .collect();
    let err = check_forward_mont_equations("x86", &steps, &without_mulx, last)
        .expect_err("a mulx with no accumulator relation is refused");
    assert!(err.contains("FWD_MISSING_EQUATION"), "{err}");
    assert!(err.contains(&format!("s{} mulx", mulx[0].index)), "{err}");
}

#[test]
fn private_shld_fixture_decodes_and_is_not_an_equation_step() {
    let steps = trimmed(SHLD_DIS, "shld_fold");
    assert_eq!(steps.iter().filter(|s| s.mnemonic == "shld").count(), 3);
    assert!(steps.iter().any(|s| s.mnemonic == "shld"));
    // The dual-carry recogniser refuses a shifted accumulate, so a shift is
    // never mistaken for a product equation.
    assert_eq!(
        shape::classify_mulx_dual_carry(&steps),
        Err("shifted-accumulate")
    );
    // `shld` is a shift, not a product/add-sub: the missing-equation check must
    // not demand an accumulator relation for it.
    let required = forward_mont_equation_mnemonics("x86");
    assert!(!required.contains(&"shld"));
    let last = steps.len();
    let derived = decoded_accumulate_set("x86", &steps);
    let accumulate = x86_forward_mont_accumulate(&steps, &derived, last);
    check_forward_mont_equations("x86", &steps, &accumulate, last)
        .expect("shld does not require an equation");
}

#[test]
fn private_sbb_rr_mask_fixture_decodes_as_the_carry_mask() {
    let steps = trimmed(SBB_DIS, "sbb_rr_mask");
    let mask: Vec<&Step> = steps
        .iter()
        .filter(|s| s.mnemonic == "sbb" && s.operands.len() == 2 && s.operands[0] == s.operands[1])
        .collect();
    assert_eq!(mask.len(), 1, "one `sbb r,r` carry mask");
    assert_eq!(mask[0].operands, vec!["rax", "rax"]);

    // The fixed-width conditional-subtract recogniser identifies the mask and
    // the four restore words, with the mask itself in the second half.
    let plan = shape::classify_mod_condsub_x86(&steps, 4, 21)
        .expect("sbb r,r fixed-width restore is recognised");
    assert_eq!(plan.mask, mask[0].index);
    assert_eq!(plan.flag, 10);
    assert_eq!(plan.restore, vec![14, 16, 18, 20]);
    assert_eq!(plan.mask_accumulate, Some(mask[0].index));

    // The generic derive treats `sbb r,r` as carry materialisation and drops
    // it; the forward-Mont/const-mul-mod accumulate builder keeps the
    // subtraction row so its equation exists.
    let derived = derive::derive_accumulate_with(&steps, &derive::x86_semantics());
    assert!(
        !derived.contains(&mask[0].index),
        "generic derive drops the self-materialising mask"
    );
    let accumulate = x86_forward_mont_accumulate(&steps, &derived, 21);
    assert!(
        accumulate.contains(&mask[0].index),
        "the structural accumulate set retains the sbb mask row"
    );
    check_forward_mont_equations("x86", &steps, &accumulate, 21)
        .expect("no missing equation for the sbb mask routine");
}
