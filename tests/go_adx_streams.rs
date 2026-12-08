//! T11.60.7.4 / T11.59.6.5: run the straight-line derivation on the decoded
//! Go `addMulVVW1024` generic and ADX paths.
//!
//! The instructions come from `tests/fixtures/go_addmulvvw1024.steps.tsv`, a
//! decoded listing of the 902-byte upstream body (HAX/engine operand order,
//! destination first).  The `CMPB supportADX` / `JE` selector is resolved by
//! following the branch edge and the fallthrough edge; no mnemonic beyond that
//! branch selects the stream.

use tekmerion::tools::arith_derive::{
    compose_body_general, compose_flag_pair, lift_flag_chains, lift_step, Arch, Base,
    CertificationLevel, DiscoveryLabel,
};
use tekmerion::tools::derive::Step;

fn decoded() -> Vec<Step> {
    let mut steps = Vec::new();
    for line in include_str!("fixtures/go_addmulvvw1024.steps.tsv").lines() {
        if line.starts_with('#') || line.trim().is_empty() {
            continue;
        }
        let fields: Vec<&str> = line.split('\t').collect();
        let offset = u32::from_str_radix(fields[0].trim_start_matches("0x"), 16).unwrap();
        let operands: Vec<String> = fields[2..].iter().map(|s| (*s).to_string()).collect();
        let mut step = Step::new(steps.len() + 1, fields[1], operands);
        step.address = offset as i64;
        steps.push(step);
    }
    steps
}

fn path(steps: &[Step], start: u32, end: u32) -> Vec<Step> {
    steps
        .iter()
        .filter(|s| (s.address as u32) >= start && (s.address as u32) < end)
        .cloned()
        .collect()
}

fn branch_edges(steps: &[Step]) -> (u32, u32) {
    let branch = steps
        .iter()
        .find(|s| s.mnemonic == "je")
        .expect("the selector branch");
    let target = u32::from_str_radix(branch.operands[0].trim_start_matches("0x"), 16).unwrap();
    let fallthrough = steps
        .iter()
        .map(|s| s.address as u32)
        .find(|&a| a > branch.address as u32)
        .expect("the instruction after the branch");
    (fallthrough, target)
}

#[test]
fn decoded_paths_and_discovery() {
    let steps = decoded();
    assert_eq!(steps.len(), 209, "the fixture is the whole decoded body");
    let (fallthrough, target) = branch_edges(&steps);
    let ret_offsets: Vec<u32> = steps
        .iter()
        .filter(|s| s.mnemonic == "ret")
        .map(|s| s.address as u32)
        .collect();
    assert_eq!(ret_offsets.len(), 2);
    let generic = path(&steps, fallthrough, ret_offsets[0]);
    let adx = path(&steps, target, ret_offsets[1]);
    println!("GENERIC_STEPS {}", generic.len());
    println!("ADX_STEPS {}", adx.len());
    println!(
        "BRANCH fallthrough={fallthrough:#x} target={target:#x} ret_generic={:#x} ret_adx={:#x}",
        ret_offsets[0], ret_offsets[1]
    );

    // Generic path: the existing single-carry pipeline.
    match lift_step(Arch::X86, &generic) {
        Ok(eq) => println!("GENERIC_LIFT_OK {:?}", eq.recurrence()),
        Err(refusal) => println!("GENERIC_LIFT_REFUSED {refusal}"),
    }
    match compose_body_general(Arch::X86, &generic) {
        Ok(composition) => println!(
            "GENERIC_COMPOSED {}",
            composition
                .relation
                .render_with(Base::Symbol, &composition.order)
        ),
        Err(refusal) => println!("GENERIC_COMPOSE_REFUSED {refusal}"),
    }
    // One iteration alone: the most favourable slice for the single-flag
    // pipeline.  This shows what it can compose without the unrolled copies.
    let one_iteration = path(&steps, 0x1f, 0x37);
    match compose_body_general(Arch::X86, &one_iteration) {
        Ok(composition) => {
            let text = composition
                .relation
                .render_with(Base::Symbol, &composition.order);
            println!("GENERIC_ONE_ITER {text}");
            assert!(
                text.contains("B^2*c"),
                "the top-word carries remain: {text}"
            );
            assert!(text.contains("rax@3") && text.contains("B*rdx@3"));
            assert!(text.contains("rax@1") && text.contains("B*rdx@1"));
            assert!(text.contains("rdi@0"));
        }
        Err(refusal) => println!("GENERIC_ONE_ITER_REFUSED {refusal}"),
    }

    // ADX path: the two-flag lift.
    let lift = lift_flag_chains(&adx).expect("the ADX body lifts");
    println!(
        "ADX_PRODUCTS {} ADX_EQUATIONS {}",
        lift.products.len(),
        lift.equations.len()
    );
    assert_eq!(lift.products.len(), 16);
    assert_eq!(lift.equations.len(), 34);

    let i0 = compose_flag_pair(&lift.equations[0], &lift.equations[1]).expect("iteration 0");
    println!("ADX_I0 {}", i0.render_with(Base::Symbol));
    let i1 = compose_flag_pair(&lift.equations[2], &lift.equations[3]).expect("iteration 1");
    println!("ADX_I1 {}", i1.render_with(Base::Symbol));

    let n = lift.equations.len();
    let recon =
        compose_flag_pair(&lift.equations[n - 2], &lift.equations[n - 1]).expect("reconciliation");
    println!("ADX_RECON {}", recon.render_with(Base::Symbol));

    let i0_text = i0.render_with(Base::Symbol);
    let i1_text = i1.render_with(Base::Symbol);
    let recon_text = recon.render_with(Base::Symbol);

    assert!(!i0_text.contains("CF@0") && !i0_text.contains("OF@0"));
    assert!(!i0_text.contains("hi@"));
    assert!(i1_text.contains("B*CF@"));
    assert!(i1_text.contains("B*OF@"));
    assert!(i1_text.contains("lo@1"));
    assert!(i1_text.contains("hi@0"));
    assert!(i1_text.contains("[rax+0x8]"));
    assert!(recon_text.contains("hi@15"));
    assert!(recon_text.contains("B*CF@"));
    assert!(recon_text.contains("B*OF@"));

    // The relation is a construction-site candidate only.
    let label = DiscoveryLabel::derived_candidate();
    println!(
        "ADX_LABEL {:?} certified={} accepted={}",
        label.level(),
        label.counts_as_certified_discovery(),
        label.counts_as_accepted_proof()
    );
    assert_eq!(label.level(), CertificationLevel::DerivedCandidate);
    assert!(!label.counts_as_certified_discovery());
    assert!(!label.counts_as_accepted_proof());
}
