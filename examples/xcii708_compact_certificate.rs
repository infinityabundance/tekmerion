//! T11.112.9 deterministic structural report for the sparse per-limb compact
//! certificate prototype.
//!
//! Run:
//!   tools/cap_cargo.sh --timeout 900 6G -- cargo run --offline \
//!       --example xcii708_compact_certificate
//!
//! The output is deterministic ASCII.  It exercises concrete synthetic
//! moduli/steps at widths 4..9 and structural certificate data at widths
//! 10..16, plus refusal demonstrations.  This is a structural/prototype check,
//! not a HOL Light kernel proof and not a measured RSA memory prediction.

use tekmerion::tools::arith_derive::{
    build_synthetic_certificate, check_certificate, check_serialized,
};

fn main() {
    println!("COMPACT_CERTIFICATE_PROTOTYPE_V1");
    println!(
        "scope=structural_synthetic_certificate_data_not_kernel_proof_not_measured_rsa_memory"
    );
    let mut summary_local = 0usize;
    let mut summary_links = 0usize;
    for width in 4..=16 {
        let cert = build_synthetic_certificate(width).expect("synthetic certificate builds");
        let outcome = check_certificate(&cert).expect("synthetic certificate checks");
        let sizes = cert.size_accounting();
        let text = cert.to_canonical_text();
        let serialized = check_serialized(&text).expect("canonical serialization checks");
        assert_eq!(serialized, outcome);
        if width <= 9 {
            summary_local += outcome.local_steps_checked;
            summary_links += outcome.links_checked;
        }
        println!(
            "width={} modulus={} inverse={} chains={} local_steps={} links={} \
             serialized_bytes={} serialized_lines={} header_bytes={} local_step_bytes={} \
             link_bytes={} boundary_records={} unique_boundary_records={} \
             max_live_boundaries={} max_live_local_steps={} max_live_links={} \
             retained_derived_theorems={} checked=yes",
            width,
            cert.modulus_relation.modulus,
            cert.modulus_relation.inverse,
            cert.chains,
            outcome.local_steps_checked,
            outcome.links_checked,
            sizes.serialized_bytes,
            sizes.serialized_lines,
            sizes.header_bytes,
            sizes.local_step_bytes,
            sizes.link_bytes,
            sizes.boundary_records,
            sizes.unique_boundary_records,
            outcome.footprint.max_live_boundaries,
            outcome.footprint.max_live_local_steps,
            outcome.footprint.max_live_links,
            outcome.footprint.retained_derived_theorems,
        );
    }
    println!(
        "summary_widths_4_9 local_steps={} links={}",
        summary_local, summary_links
    );

    let mut missing = build_synthetic_certificate(4).expect("builds");
    missing.links.remove(1);
    match check_certificate(&missing) {
        Ok(_) => println!("refusal_missing_link=UNEXPECTED_ACCEPT"),
        Err(refusal) => println!("refusal_missing_link={refusal}"),
    }

    let mut overbroad = build_synthetic_certificate(4).expect("builds");
    overbroad.links[0].to_limb = 3;
    match check_certificate(&overbroad) {
        Ok(_) => println!("refusal_overbroad_link=UNEXPECTED_ACCEPT"),
        Err(refusal) => println!("refusal_overbroad_link={refusal}"),
    }

    let mut carry = build_synthetic_certificate(4).expect("builds");
    carry.links[0].shared_carry = carry.links[0].shared_carry.wrapping_add(1);
    match check_certificate(&carry) {
        Ok(_) => println!("refusal_carry_mismatch=UNEXPECTED_ACCEPT"),
        Err(refusal) => println!("refusal_carry_mismatch={refusal}"),
    }

    let mut weight = build_synthetic_certificate(4).expect("builds");
    weight.local_steps[1].before.weight_index += 1;
    match check_certificate(&weight) {
        Ok(_) => println!("refusal_weight_mismatch=UNEXPECTED_ACCEPT"),
        Err(refusal) => println!("refusal_weight_mismatch={refusal}"),
    }

    let mut modulus = build_synthetic_certificate(4).expect("builds");
    modulus.local_steps[1].before.modulus_relation.modulus ^= 2;
    match check_certificate(&modulus) {
        Ok(_) => println!("refusal_modulus_mismatch=UNEXPECTED_ACCEPT"),
        Err(refusal) => println!("refusal_modulus_mismatch={refusal}"),
    }

    let mut swapped = build_synthetic_certificate(4).expect("builds");
    swapped.local_steps.swap(0, 1);
    match check_certificate(&swapped) {
        Ok(_) => println!("refusal_step_order=UNEXPECTED_ACCEPT"),
        Err(refusal) => println!("refusal_step_order={refusal}"),
    }
}
