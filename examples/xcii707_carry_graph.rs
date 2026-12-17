//! T11.112.8 development report: build the shared certified carry graph on the
//! committed decoded x86/ARM fixtures and print deterministic obligations.
//!
//! Run:
//!   tools/cap_cargo.sh --timeout 900 6G -- cargo run --offline \
//!       --example xcii707_carry_graph
//!
//! Fixtures are decoded listings only (no proof files): the p256 de-Montgomery
//! object has `mulx` + dual CF/OF chains, the dev-corpus `adx` object has a
//! single CF chain, the dev-corpus `lg` object has legacy `imul`/`mul`/`sub`/
//! `sbb` with no `mulx`, and the ARM dev-corpus object has one AArch64 carry
//! chain.  The program is deterministic and reads no network or proof tree.

use tekmerion::tools::arith_derive::{CarryFlag, CarryGraph};
use tekmerion::tools::derive::Step;
use tekmerion::tools::disasm;

fn x86_steps(text: &str) -> Vec<Step> {
    let steps = disasm::parse_disassembly(text);
    disasm::trim_x86_prefix(steps, "xcii707-fixture").expect("trimmed x86 fixture")
}

fn arm_steps(text: &str) -> Vec<Step> {
    disasm::parse_disassembly(text)
}

fn main() {
    let p256_text = include_str!("../tests/fixtures/xcii707/bignum_demont_p256.dis");
    let p256_steps = x86_steps(p256_text);
    let mut p256 = CarryGraph::from_x86_steps(&p256_steps).expect("p256 graph");
    println!(
        "P256 instructions={} mulx={} adcx={} adox={} products={} segments={} chains={} clobbers={}",
        p256_steps.len(),
        p256_steps.iter().filter(|s| s.mnemonic == "mulx").count(),
        p256_steps.iter().filter(|s| s.mnemonic == "adcx").count(),
        p256_steps.iter().filter(|s| s.mnemonic == "adox").count(),
        p256.products().len(),
        p256.segments().len(),
        p256.chains().len(),
        p256.clobbers().len()
    );
    let cf_chains = p256.chain_ids_for_flag(CarryFlag::Cf);
    let of_chains = p256.chain_ids_for_flag(CarryFlag::Of);
    println!("P256 cf_chains={cf_chains:?} of_chains={of_chains:?}");
    for chain_id in cf_chains.iter().chain(of_chains.iter()) {
        let certificate = p256.certify_chain(*chain_id).expect("p256 chain certifies");
        println!(
            "P256 certified chain={} flag={} width={} segments={} relation={}",
            chain_id,
            certificate.flag(),
            certificate.width(),
            certificate.segments().len(),
            certificate.render_composed()
        );
    }
    let combined = p256
        .combine_cf_of(cf_chains[0], of_chains[0])
        .expect("p256 first-block CF+OF combine");
    println!("P256_COMBINED\n{}", combined.render_obligations());

    let adx_text = include_str!("../tests/fixtures/xcii707/bignum_demont_x86_adx_n4.dis");
    let adx_steps = x86_steps(adx_text);
    let adx = CarryGraph::from_x86_steps(&adx_steps).expect("adx graph");
    println!(
        "ADX instructions={} mulx={} adcx={} adox={} products={} segments={} chains={} cf_chains={} of_chains={} clobbers={}",
        adx_steps.len(),
        adx_steps.iter().filter(|s| s.mnemonic == "mulx").count(),
        adx_steps.iter().filter(|s| s.mnemonic == "adcx").count(),
        adx_steps.iter().filter(|s| s.mnemonic == "adox").count(),
        adx.products().len(),
        adx.segments().len(),
        adx.chains().len(),
        adx.chain_ids_for_flag(CarryFlag::Cf).len(),
        adx.chain_ids_for_flag(CarryFlag::Of).len(),
        adx.clobbers().len()
    );
    println!("ADX_REPORT\n{}", adx.render_obligations());

    let lg_text = include_str!("../tests/fixtures/xcii707/bignum_demont_x86_lg_n4.dis");
    let lg_steps = x86_steps(lg_text);
    let lg = CarryGraph::from_x86_steps(&lg_steps).expect("lg graph");
    println!(
        "LG instructions={} mulx={} adcx={} adox={} imul={} mul={} sub={} sbb={} products={} segments={} chains={} cf_chains={} of_chains={} clobbers={}",
        lg_steps.len(),
        lg_steps.iter().filter(|s| s.mnemonic == "mulx").count(),
        lg_steps.iter().filter(|s| s.mnemonic == "adcx").count(),
        lg_steps.iter().filter(|s| s.mnemonic == "adox").count(),
        lg_steps.iter().filter(|s| s.mnemonic == "imul").count(),
        lg_steps.iter().filter(|s| s.mnemonic == "mul").count(),
        lg_steps.iter().filter(|s| s.mnemonic == "sub").count(),
        lg_steps.iter().filter(|s| s.mnemonic == "sbb").count(),
        lg.products().len(),
        lg.segments().len(),
        lg.chains().len(),
        lg.chain_ids_for_flag(CarryFlag::Cf).len(),
        lg.chain_ids_for_flag(CarryFlag::Of).len(),
        lg.clobbers().len()
    );
    println!("LG_REPORT\n{}", lg.render_obligations());

    let arm_text = include_str!("../tests/fixtures/xcii707/bignum_demont_dev_n4.dis");
    let arm_steps = arm_steps(arm_text);
    let mut arm = CarryGraph::from_arm_steps(&arm_steps).expect("arm graph");
    let arm_chain = arm.chain_ids_for_flag(CarryFlag::C)[0];
    let arm_cert = arm.certify_chain(arm_chain).expect("ARM chain certifies");
    println!(
        "ARM instructions={} segments={} chains={} chain={} flag={} width={} segments_in_chain={}",
        arm_steps.len(),
        arm.segments().len(),
        arm.chains().len(),
        arm_chain,
        arm_cert.flag(),
        arm_cert.width(),
        arm_cert.segments().len()
    );
    println!("ARM_REPORT\n{}", arm.render_obligations());
}
