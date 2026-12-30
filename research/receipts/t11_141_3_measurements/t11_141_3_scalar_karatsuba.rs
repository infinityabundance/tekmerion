//! T11.141.3 — certified scalar Karatsuba product-reconstruction recognizer.
//!
//! Positive/negative controls for the certified product-reconstruction
//! interface on the permitted unoptimised p256 development objects (public
//! queries/objects only; proof trees are never read) and on synthetic decoded
//! slices for the scalar and vector bases, missing sign-magnitude, missing
//! product reconstruction and limb/width rules.

use std::collections::BTreeSet;
use std::path::PathBuf;

use tekmerion::tools::derive::Step;
use tekmerion::tools::disasm;
use tekmerion::tools::emit::shape::{self, ModMulOp, MontIdiom, ProductReconstructionBasis};

fn repo() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn steps(rows: &[(&str, &str)]) -> Vec<Step> {
    rows.iter()
        .enumerate()
        .map(|(i, (m, o))| Step {
            index: i + 1,
            mnemonic: m.to_string(),
            operands: disasm::split_operands(o),
            raw: String::new(),
            address: (i as i64) * 4,
        })
        .collect()
}

fn unopt(name: &str) -> Vec<Step> {
    let obj = repo().join(".bench/s2n-bignum/arm/p256/unopt").join(name);
    disasm::disassemble(&obj, None, None).unwrap_or_else(|e| panic!("{}: {e}", obj.display()))
}

fn arm_object(rel: &str) -> Vec<Step> {
    let obj = repo().join(".bench/s2n-bignum/arm").join(rel);
    disasm::disassemble(&obj, None, None).unwrap_or_else(|e| panic!("{}: {e}", obj.display()))
}

#[test]
fn scalar_p256_montmul_and_montsqr_are_certified() {
    for (name, op) in [
        ("bignum_montmul_p256_base.o", ModMulOp::Mul),
        ("bignum_montsqr_p256_base.o", ModMulOp::Sqr),
    ] {
        let steps = unopt(name);
        let result = shape::classify_montmul(&steps, op, 4);
        match result {
            Ok(plan) => {
                assert_eq!(plan.idiom, MontIdiom::KaratsubaProduct, "{name}");
                let rec = plan
                    .reconstruction
                    .as_ref()
                    .unwrap_or_else(|| panic!("{name}: no certified reconstruction"));
                assert_eq!(
                    rec.basis,
                    ProductReconstructionBasis::ScalarWidening,
                    "{name}"
                );
                assert_eq!(rec.half_limbs, 2, "{name}");
                assert_eq!(rec.base_bits, 128, "{name}");
                assert!(rec.signed_product_blocks >= 1, "{name}");
                assert!(
                    plan.interface().contains("P0 + B*(P0+P2+D)"),
                    "{name}: {}",
                    plan.interface()
                );
            }
            Err(reason) => panic!("{name}: refused: {reason}"),
        }
    }
}

/// A complete synthetic scalar block: a 2x2 Karatsuba product with two
/// widening products, two scalar signed differences, a sign-magnitude cross
/// and the accumulator combination, followed by a small corrected store tail.
fn synthetic_scalar_slice() -> Vec<Step> {
    steps(&[
        ("ldp", "x3, x4, [x1]"),
        ("ldp", "x5, x6, [x1, #0x10]"),
        ("mul", "x11, x3, x5"),
        ("mul", "x13, x4, x6"),
        ("umulh", "x12, x3, x5"),
        ("adds", "x16, x11, x13"),
        ("umulh", "x14, x4, x6"),
        ("adcs", "x17, x12, x14"),
        ("adcs", "x14, x14, xzr"),
        ("adds", "x12, x12, x16"),
        ("adcs", "x13, x13, x17"),
        ("adcs", "x14, x14, xzr"),
        ("subs", "x15, x3, x4"),
        ("cneg", "x15, x15, lo"),
        ("csetm", "x1, lo"),
        ("subs", "x17, x6, x5"),
        ("cneg", "x17, x17, lo"),
        ("mul", "x16, x15, x17"),
        ("umulh", "x17, x15, x17"),
        ("cinv", "x1, x1, lo"),
        ("eor", "x16, x16, x1"),
        ("eor", "x17, x17, x1"),
        ("cmn", "x1, #0x1"),
        ("adcs", "x12, x12, x16"),
        ("adcs", "x13, x13, x17"),
        ("adc", "x14, x14, x1"),
        ("adds", "x11, x11, x11"),
        ("mov", "x2, #0xffffffff"),
        ("and", "x2, x2, x1"),
        ("stp", "x12, x13, [x0]"),
        ("stp", "x14, x15, [x0, #0x10]"),
        ("ret", ""),
    ])
}

#[test]
fn synthetic_scalar_block_is_certified() {
    let slice = synthetic_scalar_slice();
    let last = slice.len();
    let rec = shape::recover_product_reconstruction(&slice, ModMulOp::Sqr, 4, last)
        .unwrap_or_else(|e| panic!("synthetic certified block refused: {e}"));
    assert_eq!(rec.basis, ProductReconstructionBasis::ScalarWidening);
    assert_eq!(rec.half_limbs, 2);
    assert_eq!(rec.base_bits, 128);
    assert_eq!(rec.signed_product_blocks, 1);
    assert!(rec.summary.contains("SignedDifference") || rec.summary.contains("signed_product"));

    // Adding a vector partial-product instruction selects the vector basis while
    // keeping the same certified signed-product block.
    let mut vector = synthetic_scalar_slice();
    vector.insert(
        0,
        Step::new(1, "rev64", vec!["v16.4s".into(), "v20.4s".into()]),
    );
    for (i, step) in vector.iter_mut().enumerate() {
        step.index = i + 1;
    }
    let rec_vec = shape::recover_product_reconstruction(&vector, ModMulOp::Sqr, 4, vector.len())
        .expect("vector-basis block certifies");
    assert_eq!(rec_vec.basis, ProductReconstructionBasis::VectorPartial);

    // Flipping the vector instruction to a scalar add leaves the certified
    // scalar block intact: the vector presence was never the certified gate.
    let mut scalar_again = vector.clone();
    scalar_again[0].mnemonic = "add".into();
    scalar_again[0].operands = vec!["x20".into(), "x21".into(), "x22".into()];
    let rec_scalar =
        shape::recover_product_reconstruction(&scalar_again, ModMulOp::Sqr, 4, scalar_again.len())
            .expect("scalar block certifies without vector ops");
    assert_eq!(rec_scalar.basis, ProductReconstructionBasis::ScalarWidening);

    // Missing sign-magnitude: removing every cneg refuses before the cross.
    let mut no_cneg = synthetic_scalar_slice();
    for step in &mut no_cneg {
        if step.mnemonic == "cneg" {
            step.mnemonic = "add".into();
        }
    }
    assert_eq!(
        shape::recover_product_reconstruction(&no_cneg, ModMulOp::Sqr, 4, no_cneg.len()),
        Err("montgomery-karatsuba-no-sign-magnitude")
    );

    // Missing sign-magnitude mask inversion: removing cinv refuses.
    let mut no_cinv = synthetic_scalar_slice();
    for step in &mut no_cinv {
        if step.mnemonic == "cinv" {
            step.mnemonic = "add".into();
        }
    }
    let err = shape::recover_product_reconstruction(&no_cinv, ModMulOp::Sqr, 4, no_cinv.len())
        .expect_err("cross without cinv must refuse");
    assert!(
        err == "montgomery-karatsuba-no-sign-magnitude"
            || err == "montgomery-karatsuba-no-signed-difference",
        "unexpected refusal {err}"
    );

    // Missing product reconstruction: removing the accumulation additions keeps
    // the signed differences and products but removes the reconstruction.
    let mut no_accumulate = synthetic_scalar_slice();
    for step in &mut no_accumulate {
        if matches!(step.mnemonic.as_str(), "adds" | "adcs" | "adc") {
            step.mnemonic = "add".into();
        }
    }
    assert_eq!(
        shape::recover_product_reconstruction(
            &no_accumulate,
            ModMulOp::Sqr,
            4,
            no_accumulate.len()
        ),
        Err("montgomery-karatsuba-no-product-reconstruction")
    );

    // Missing scalar products: removing the two widening half products leaves
    // no scalar product operation.
    let mut no_products = synthetic_scalar_slice();
    for step in &mut no_products {
        if step.mnemonic == "mul" || step.mnemonic == "umulh" {
            step.mnemonic = "add".into();
        }
    }
    assert_eq!(
        shape::recover_product_reconstruction(&no_products, ModMulOp::Sqr, 4, no_products.len()),
        Err("montgomery-karatsuba-no-scalar-product")
    );

    // Limb/width rule: a 2-limb declared result cannot contain a 2-limb half
    // split and is refused as not certified rather than by a 4/6/9 literal.
    let err = shape::recover_product_reconstruction(&synthetic_scalar_slice(), ModMulOp::Sqr, 2, 0)
        .expect_err("2-limb width must refuse");
    assert_eq!(err, "montgomery-karatsuba-width-not-certified");

    // A 6-limb declared result with only 4 input limbs does not match the
    // decoded half split (the load map does not cover limbs 0..5).
    let err = shape::recover_product_reconstruction(&synthetic_scalar_slice(), ModMulOp::Sqr, 6, 0)
        .expect_err("undeclared width must refuse");
    assert_eq!(err, "montgomery-karatsuba-width-not-certified");

    let _ = BTreeSet::<String>::new();
}

/// The optimised vector slices interleave the vector partial products with the
/// scalar signed differences, so they are certified through the decoded
/// vector-basis certificate (not through the vector-mnemonic presence gate):
/// the basis is recorded positively, the P521 fold width is certified by the
/// base-fit rule, and removing every `cneg` still refuses the missing
/// sign-magnitude relation.
#[test]
fn optimised_vector_basis_is_certified_and_sign_flip_is_refused() {
    for (rel, limbs) in [
        ("p256/bignum_montmul_p256.o", 4usize),
        ("p521/bignum_montmul_p521.o", 9usize),
    ] {
        let steps = arm_object(rel);
        let plan = shape::classify_montmul(&steps, ModMulOp::Mul, limbs)
            .unwrap_or_else(|e| panic!("{rel}: refused: {e}"));
        assert_eq!(plan.idiom, MontIdiom::KaratsubaProduct, "{rel}");
        assert_eq!(
            plan.reconstruction
                .as_ref()
                .expect("vector reconstruction")
                .basis,
            ProductReconstructionBasis::VectorPartial,
            "{rel}"
        );

        let mut no_sign = steps.clone();
        let mut flipped = 0;
        for step in &mut no_sign {
            if step.mnemonic == "cneg" {
                step.mnemonic = "add".into();
                flipped += 1;
            }
        }
        assert!(flipped > 0, "{rel}: object has sign-magnitude differences");
        assert_eq!(
            shape::classify_montmul(&no_sign, ModMulOp::Mul, limbs),
            Err("montgomery-karatsuba-no-sign-magnitude"),
            "{rel}: missing sign-magnitude must refuse"
        );
    }
}
